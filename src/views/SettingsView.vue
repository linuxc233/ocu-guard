<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { defaultConfig, type Config, type ExternalDisplayItem, type Snapshot } from "../types";

const props = defineProps<{
  config: Config;
  externalDisplays: ExternalDisplayItem[];
  version: string;
}>();

const form = reactive<Config>(JSON.parse(JSON.stringify(props.config)));
const appsText = ref(props.config.meeting_apps.join("\n"));
const workstationText = ref((props.config.workstation_display_codes ?? []).join("\n"));
const lockedFlash = ref(false);
const releaseCount = computed(() => {
  const v = form.unlock_release_count;
  return typeof v === "number" && Number.isFinite(v) ? v : null;
});
const saved = ref(false);
const busy = ref(false);
const error = ref("");
const confirmClear = ref(false);

const rhythmPresets = [
  { label: "标准护眼", detail: "40 / 3分", work: 40, brk: 3 },
  { label: "番茄专注", detail: "25 / 5分", work: 25, brk: 5 },
  { label: "深度开发", detail: "50 / 5分", work: 50, brk: 5 },
];

function applyPreset(work: number, brk: number) {
  form.work_minutes = work;
  form.break_minutes = brk;
}

const idleOrderWarning = computed(
  () =>
    Number.isFinite(form.idle_pause_seconds) &&
    Number.isFinite(form.idle_reset_seconds) &&
    form.idle_reset_seconds < form.idle_pause_seconds,
);

const isDirty = computed(() => {
  const current: Config = {
    ...form,
    meeting_apps: appsText.value
      .split(/\n+/)
      .map((line) => line.trim())
      .filter(Boolean),
    workstation_display_codes: workstationText.value
      .split(/\n+/)
      .map((line) => line.trim().toLowerCase())
      .filter(Boolean),
  };
  return configKey(current) !== configKey(props.config);
});

function configKey(config: Config) {
  return JSON.stringify(config);
}

function applyConfig(config: Config) {
  Object.assign(form, JSON.parse(JSON.stringify(config)));
  appsText.value = config.meeting_apps.join("\n");
  workstationText.value = (config.workstation_display_codes ?? []).join("\n");
}

let syncedKey = configKey(props.config);

watch(
  () => props.config,
  (config) => {
    const key = configKey(config);
    if (key === syncedKey) return;
    syncedKey = key;
    applyConfig(config);
  },
  { deep: true },
);

function flash() {
  saved.value = true;
  window.setTimeout(() => (saved.value = false), 1600);
}

function clampNumber(value: unknown, fallback: number, min: number, max: number) {
  const n = Math.round(Number(value));
  if (!Number.isFinite(n)) return fallback;
  return Math.min(max, Math.max(min, n));
}

async function save() {
  busy.value = true;
  error.value = "";
  try {
    form.work_minutes = clampNumber(form.work_minutes, 40, 1, 240);
    form.break_minutes = clampNumber(form.break_minutes, 3, 1, 120);
    form.delay_minutes = clampNumber(form.delay_minutes, 5, 1, 60);
    form.delay_quota = clampNumber(form.delay_quota, 1, 0, 10);
    // 清空输入框时 v-model.number 得到 ""（Number("") === 0），会静默存成 0（必须休满），
    // 因此空值/非法值回退默认 3
    const rawRelease = form.unlock_release_count;
    form.unlock_release_count =
      typeof rawRelease === "number" && Number.isFinite(rawRelease)
        ? clampNumber(rawRelease, 3, 0, 10)
        : 3;
    form.idle_pause_seconds = clampNumber(form.idle_pause_seconds, 60, 10, 3600);
    form.idle_reset_seconds = clampNumber(
      form.idle_reset_seconds,
      300,
      Math.max(30, form.idle_pause_seconds),
      7200,
    );
    form.sedentary_minutes = clampNumber(form.sedentary_minutes, 60, 1, 600);
    form.meeting_apps = appsText.value
      .split(/\n+/)
      .map((line) => line.trim())
      .filter(Boolean);
    form.workstation_display_codes = workstationText.value
      .split(/\n+/)
      .map((line) => line.trim().toLowerCase())
      .filter(Boolean);
    const snap = await invoke<Snapshot>("update_config", {
      config: { ...form },
    });
    syncedKey = configKey(snap.config);
    applyConfig(snap.config);
    flash();
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

function resetDefaults() {
  Object.assign(form, JSON.parse(JSON.stringify(defaultConfig)));
  appsText.value = defaultConfig.meeting_apps.join("\n");
  workstationText.value = defaultConfig.workstation_display_codes.join("\n");
}

async function lockWorkstationDisplays() {
  if (!props.externalDisplays.length) return;
  try {
    const snap = await invoke<Snapshot>("lock_workstation_displays");
    syncedKey = configKey(snap.config);
    applyConfig(snap.config);
    lockedFlash.value = true;
    window.setTimeout(() => (lockedFlash.value = false), 1600);
  } catch (e) {
    error.value = String(e);
  }
}

async function clearData() {
  if (!confirmClear.value) {
    confirmClear.value = true;
    return;
  }
  await invoke("clear_data");
  confirmClear.value = false;
}

function testNotification() {
  invoke("test_notification").catch((error) => console.error(error));
}

function onKeydown(event: KeyboardEvent) {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
    event.preventDefault();
    if (!busy.value) save();
  }
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onUnmounted(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <div class="settings">
    <section class="group">
      <h3>节奏</h3>
      <div class="presets">
        <button
          v-for="p in rhythmPresets"
          :key="p.label"
          class="preset-chip"
          :class="{ active: form.work_minutes === p.work && form.break_minutes === p.brk }"
          @click="applyPreset(p.work, p.brk)"
        >
          <b>{{ p.label }}</b>
          <span>{{ p.detail }}</span>
        </button>
      </div>
      <div class="grid">
        <label>
          <span>工作时长（分钟）</span>
          <input v-model.number="form.work_minutes" type="number" min="1" max="240" />
        </label>
        <label>
          <span>休息时长（分钟）</span>
          <input v-model.number="form.break_minutes" type="number" min="1" max="60" />
        </label>
        <label>
          <span>久坐提醒间隔（分钟）</span>
          <input v-model.number="form.sedentary_minutes" type="number" min="15" max="300" />
        </label>
        <label>
          <span>空闲暂停阈值（秒）</span>
          <input v-model.number="form.idle_pause_seconds" type="number" min="10" max="600" />
        </label>
        <label>
          <span>空闲重置阈值（秒）</span>
          <input v-model.number="form.idle_reset_seconds" type="number" min="60" max="3600" />
        </label>
        <label>
          <span>每日延迟额度（次）</span>
          <input v-model.number="form.delay_quota" type="number" min="0" max="10" />
        </label>
        <label>
          <span>休息解除解锁次数（次，0 必须休满）</span>
          <input v-model.number="form.unlock_release_count" type="number" min="0" max="10" />
        </label>
        <label>
          <span>每次延迟（分钟）</span>
          <input v-model.number="form.delay_minutes" type="number" min="1" max="30" />
        </label>
      </div>
      <p v-if="idleOrderWarning" class="warn-hint">
        空闲重置阈值应大于等于空闲暂停阈值，保存时将自动校正。
      </p>
      <p class="hint">
        <template v-if="releaseCount !== null && releaseCount > 0">
          强制休息中连续解锁 {{ releaseCount }} 次会自动解除本次强制休息，本次休息记为未完成。
        </template>
        <template v-else-if="releaseCount === 0">设为 0：必须休满休息时长，不可提前解锁解除。</template>
        <template v-else>强制休息中连续解锁达到设定次数会自动解除本次休息。</template>
      </p>
    </section>

    <section class="group">
      <h3>会议识别</h3>
      <p class="hint">
        麦克风 / 摄像头占用是主信号；下面这些 App 在前台超过 45 秒也会被视为会议。每行一个
        Bundle ID。
      </p>
      <textarea v-model="appsText" rows="5" spellcheck="false"></textarea>
      <div class="toggles">
        <label class="switch">
          <input v-model="form.detect_camera" type="checkbox" />
          <span class="track"></span>
          <span>检测摄像头占用</span>
        </label>
      </div>
    </section>

    <section class="group">
      <h3>外接屏幕与工位锁定</h3>
      <p class="hint">
        仅当外接屏幕只有 1 台且识别为电视（且不在工位编码内）时，弹窗 5 秒后自动进入演示模式；普通外接显示器或工位多屏不提示、不切演示模式。
      </p>
      <div v-if="externalDisplays.length" class="display-list">
        <div v-for="d in externalDisplays" :key="d.code" class="display-item">
          <div class="display-meta">
            <b>{{ d.name }}</b>
            <code>{{ d.code }}</code>
          </div>
          <span class="pill" :class="d.is_workstation ? 'ok' : d.is_tv ? 'tv' : 'plain'">
            {{ d.is_workstation ? "工位已锁定" : d.is_tv ? "电视" : "普通屏" }}
          </span>
        </div>
      </div>
      <p v-else class="hint">当前未连接外接显示器。</p>
      <button
        class="mini-btn"
        :disabled="!externalDisplays.length"
        @click="lockWorkstationDisplays"
      >
        {{ lockedFlash ? "已锁定当前工位屏 ✓" : "锁定当前外接屏为工位显示器" }}
      </button>
      <label class="field-label">
        <span>已锁定工位显示设备编码（每行一个，如 vendor:model:serial）</span>
        <textarea v-model="workstationText" rows="3" spellcheck="false"></textarea>
      </label>
    </section>

    <section class="group">
      <h3>外观与启动</h3>
      <div class="toggles">
        <label class="switch">
          <input v-model="form.show_menu_bar_time" type="checkbox" />
          <span class="track"></span>
          <span>菜单栏显示倒计时</span>
        </label>
        <label class="switch">
          <input v-model="form.notifications_enabled" type="checkbox" />
          <span class="track"></span>
          <span>系统通知</span>
        </label>
        <label class="switch">
          <input v-model="form.launch_at_login" type="checkbox" />
          <span class="track"></span>
          <span>登录时自动启动</span>
        </label>
      </div>
      <button class="mini-btn" @click="testNotification">发送测试通知</button>
    </section>

    <section class="group">
      <h3>快捷键</h3>
      <div class="keys">
        <div><kbd>⌘ ⇧ P</kbd><span>暂停 / 恢复</span></div>
        <div><kbd>⌘ ⇧ D</kbd><span>切换演示模式</span></div>
        <div><kbd>⌘ ⇧ B</kbd><span>立即休息</span></div>
      </div>
    </section>

    <section class="group">
      <h3>传感器</h3>
      <div class="rows">
        <div><span>麦克风占用</span><b class="ok">CoreAudio</b></div>
        <div>
          <span>摄像头占用</span>
          <b :class="form.detect_camera ? 'ok' : 'off'">
            {{ form.detect_camera ? "已启用" : "已关闭" }}
          </b>
        </div>
        <div><span>前台 App</span><b class="ok">NSWorkspace</b></div>
        <div><span>外接屏 / 电视识别</span><b class="ok">CoreGraphics · CoreDisplay</b></div>
        <div><span>锁屏</span><b class="ok">CGSession</b></div>
      </div>
      <p class="hint">
        仅单台外接电视触发 5 秒自动演示提示；恢复工位双屏或断开电视后自动退出。
      </p>
    </section>

    <section class="group danger">
      <h3>数据与隐私</h3>
      <div class="row">
        <p class="hint">
          统计与会议记忆均保存在本机私有 SQLite（仅当前用户可读，不联网）。清空仅清除历史统计与会议记忆，不会重置节奏设置和工位屏锁定。
        </p>
        <button v-if="!confirmClear" class="danger-btn" @click="clearData">清空数据</button>
        <template v-else>
          <button class="danger-btn" @click="clearData">确定清空</button>
          <button class="mini-btn" @click="confirmClear = false">取消</button>
        </template>
      </div>
    </section>

    <div class="savebar">
      <button class="reset" @click="resetDefaults">恢复默认</button>
      <button
        class="primary"
        :disabled="busy"
        :class="{ done: saved, dirty: isDirty && !saved }"
        @click="save"
      >
        <span>
          {{ busy ? "保存中…" : saved ? "已保存 ✓" : isDirty ? "保存修改" : "保存设置" }}
        </span>
        <kbd>⌘S</kbd>
      </button>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
    <div class="version">ocu-guard v{{ version }} · 本地运行，不联网</div>
  </div>
</template>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding-bottom: 6px;
}

.group {
  display: flex;
  flex-direction: column;
  gap: 10px;
  background: var(--bg-card);
  border: 1px solid var(--line);
  border-radius: var(--radius-card);
  padding: 13px 14px;
  box-shadow: inset 0 1px 0 var(--inner-highlight);
}

.group h3 {
  margin: 0;
  font-size: 11px;
  font-weight: 650;
  color: var(--text-dim);
  letter-spacing: 0.4px;
}

.hint {
  margin: 0;
  font-size: 10.5px;
  line-height: 1.5;
  color: var(--text-dim);
}

.warn-hint {
  margin: 0;
  font-size: 10.5px;
  line-height: 1.45;
  color: var(--amber);
  background: var(--amber-soft);
  padding: 6px 9px;
  border-radius: 9px;
}

.presets {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 6px;
}

.preset-chip {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  padding: 7px 6px;
  border-radius: 11px;
  background: var(--bg-elevated);
  border: 1px solid var(--line);
}

.preset-chip b {
  font-size: 10.5px;
  font-weight: 600;
}

.preset-chip span {
  font-size: 9.5px;
  color: var(--text-dim);
}

.preset-chip:hover {
  border-color: var(--line-strong);
  background: var(--bg-hover);
}

.preset-chip.active {
  background: var(--accent-soft);
  border-color: rgba(59, 130, 246, 0.35);
  color: var(--accent);
}

.preset-chip.active span {
  color: var(--accent);
}

.grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 9px;
}

.grid label {
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 10.5px;
  color: var(--text-dim);
}

input[type="number"],
textarea {
  width: 100%;
  background: var(--bg-elevated);
  border: 1px solid var(--line);
  border-radius: 10px;
  padding: 7px 10px;
  font-size: 12px;
  outline: none;
}

input[type="number"]:focus,
textarea:focus {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}

textarea {
  resize: vertical;
  font-family: "SF Mono", ui-monospace, monospace;
  font-size: 10.5px;
  line-height: 1.6;
}

.toggles {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.switch {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 11.5px;
  cursor: pointer;
}

.switch input {
  display: none;
}

.switch .track {
  width: 38px;
  height: 22px;
  border-radius: var(--radius-pill);
  background: var(--line-strong);
  position: relative;
  transition: background-color 0.25s var(--ease-smooth);
  flex: none;
}

.switch .track::after {
  content: "";
  position: absolute;
  top: 2px;
  left: 2px;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 2px 5px rgba(0, 0, 0, 0.22);
  transition: transform 0.28s var(--ease-spring);
}

.switch input:checked + .track {
  background: var(--accent);
}

.switch input:checked + .track::after {
  transform: translateX(16px);
}

.keys,
.rows {
  display: flex;
  flex-direction: column;
  gap: 7px;
  font-size: 11.5px;
}

.keys div,
.rows div {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.keys kbd {
  font-family: "SF Mono", ui-monospace, monospace;
  font-size: 10px;
  background: var(--bg-elevated);
  border: 1px solid var(--line);
  border-radius: 7px;
  padding: 2px 8px;
}

.keys span,
.rows span {
  color: var(--text-dim);
}

.rows b {
  font-weight: 600;
  font-size: 10.5px;
}

.rows .ok {
  color: var(--green);
}

.rows .off {
  color: var(--text-dim);
}

.mini-btn {
  align-self: flex-start;
  font-size: 11px;
  font-weight: 550;
  color: var(--accent);
  background: var(--accent-soft);
  padding: 6px 12px;
  border-radius: var(--radius-pill);
}

.mini-btn:hover:not(:disabled) {
  background: var(--bg-hover);
}

.mini-btn:disabled {
  opacity: 0.45;
  cursor: default;
}

.display-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.display-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 7px 10px;
  border-radius: 10px;
  background: var(--bg-elevated);
  border: 1px solid var(--line);
}

.display-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.display-meta b {
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.display-meta code {
  font-family: "SF Mono", ui-monospace, monospace;
  font-size: 9.5px;
  color: var(--text-dim);
}

.pill {
  flex: none;
  font-size: 9.5px;
  font-weight: 600;
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--bg-card);
  color: var(--text-dim);
  border: 1px solid var(--line);
}

.pill.ok {
  background: var(--green-soft);
  color: var(--green);
  border-color: transparent;
}

.pill.tv {
  background: var(--purple-soft);
  color: var(--purple);
  border-color: transparent;
}

.field-label {
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 10px;
  color: var(--text-dim);
}

.danger {
  border-color: rgba(220, 38, 38, 0.18);
}

.row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.row .hint {
  flex: 1;
}

.danger-btn {
  font-size: 11px;
  font-weight: 550;
  color: var(--red);
  background: var(--red-soft);
  padding: 6px 12px;
  border-radius: var(--radius-pill);
  white-space: nowrap;
}

.danger-btn:hover {
  filter: brightness(0.95);
}

.savebar {
  position: sticky;
  bottom: -16px;
  display: flex;
  gap: 8px;
  padding: 12px 0 14px;
  margin-top: 2px;
  background: linear-gradient(to top, var(--bg) 74%, transparent);
}

.savebar button {
  padding: 11px 0;
  border-radius: var(--radius-pill);
  font-size: 12px;
  font-weight: 550;
  background: var(--bg-elevated);
  border: 1px solid var(--line);
}

.savebar button:hover:not(:disabled) {
  background: var(--bg-hover);
}

.savebar button.reset {
  flex: 0 0 auto;
  padding: 11px 16px;
  color: var(--text-dim);
}

.savebar button.primary {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 11px 0;
  font-size: 12.5px;
  font-weight: 650;
  letter-spacing: 0.25px;
  background: var(--accent);
  border-color: transparent;
  color: #fff;
  box-shadow: 0 6px 18px var(--accent-soft);
}

.savebar button.primary:hover:not(:disabled) {
  background: var(--accent-hover);
  transform: translateY(-1px);
  box-shadow: 0 8px 22px var(--accent-soft);
}

.savebar button.primary.done {
  background: var(--green);
  box-shadow: 0 6px 18px var(--green-soft);
}

.savebar button.primary.dirty {
  box-shadow: 0 8px 22px var(--accent-soft), 0 0 0 3px var(--accent-soft);
}

.savebar button.primary kbd {
  font-family: "SF Mono", ui-monospace, monospace;
  font-size: 10px;
  font-weight: 600;
  padding: 2px 7px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.22);
  line-height: 1.4;
}

.savebar button:disabled {
  opacity: 0.7;
  cursor: default;
  transform: none;
}

.error {
  margin: 0;
  font-size: 10.5px;
  color: var(--red);
  word-break: break-word;
}

.version {
  text-align: center;
  font-size: 9.5px;
  color: var(--text-dim);
  padding-top: 2px;
}
</style>
