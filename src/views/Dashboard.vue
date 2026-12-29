<script setup lang="ts">
import { computed } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { fmt, fmtMinutes, type Snapshot } from "../types";

const props = defineProps<{ snap: Snapshot }>();
const emit = defineEmits<{ navigate: [tab: "stats" | "settings"] }>();

const circle = 2 * Math.PI * 52;

const pct = computed(() => {
  const s = props.snap;
  if (s.phase === "break") {
    return s.break_total ? Math.max(0, s.break_remaining / s.break_total) : 0;
  }
  if (s.phase === "break_pending") return 1;
  if (s.queued) return 1;
  return s.work_seconds ? Math.min(1, s.focus_seconds / s.work_seconds) : 0;
});

const centerTime = computed(() => {
  const s = props.snap;
  if (s.phase === "break") return fmt(s.break_remaining);
  if (s.phase === "break_pending") return fmt(s.pending_remaining);
  return fmt(Math.max(0, s.work_seconds - s.focus_seconds));
});

const centerLabel = computed(() => {
  const s = props.snap;
  if (s.phase === "break") return "休息剩余";
  if (s.phase === "break_pending") return "即将开始休息";
  if (s.phase === "paused") return "已暂停";
  if (s.queued) return "休息已排队";
  return "距离休息";
});

const tone = computed(() => {
  const s = props.snap;
  if (s.phase === "break") return "green";
  if (s.queued) return s.in_presentation ? "purple" : "amber";
  if (s.in_presentation) return "purple";
  if (s.phase === "paused") return "dim";
  return "blue";
});

const statusTone = computed(() => {
  const s = props.snap;
  if (s.phase === "break") return "green";
  if (s.queued) return "amber";
  if (s.in_presentation) return "purple";
  if (s.phase === "paused") return "dim";
  return "blue";
});

const canDelay = computed(() => {
  const s = props.snap;
  return (
    s.phase === "focus" &&
    !s.queued &&
    s.delay_left > 0 &&
    s.work_seconds - s.focus_seconds <= 180
  );
});

const tvProgress = computed(() => {
  const rem = props.snap.tv_prompt_remaining;
  if (rem <= 0) return 0;
  return Math.max(0, Math.min(100, (rem / 5) * 100));
});

const tvHeading = computed(() => {
  const name = props.snap.tv_name?.trim();
  if (name && name !== "外接电视") return `检测到外接电视 · ${name}`;
  return "检测到外接电视";
});

const nextGuide = computed(() => {
  const s = props.snap;
  const rel = s.config.unlock_release_count;
  const releaseTip = rel > 0 ? `应急连解 ${rel} 次可解除` : "必须休满不可提前解除";
  if (s.phase === "break") {
    return `远眺放松眼睛 · ${releaseTip}`;
  }
  if (s.phase === "break_pending") {
    return "会议或演示已结束，倒计时归零后自动锁屏休息";
  }
  if (s.phase === "paused") {
    return "计时已暂停，期间不会锁屏，随时可点下方恢复";
  }
  if (s.queued && s.in_presentation) {
    return "演示保护中，退出演示后 3 分钟开始休息";
  }
  if (s.queued && s.in_meeting) {
    return "会议顺延中，会议结束后 3 分钟自动锁屏休息";
  }
  if (s.in_presentation) {
    return "演示保护已开启 · 到点仅角落轻提示，不强制锁屏";
  }
  if (s.in_meeting) {
    return "识别到会议中 · 到点自动顺延，不打断发言";
  }
  if (s.idle_seconds >= s.config.idle_pause_seconds) {
    return "检测到暂时离开 · 计时已自动暂停，回来后继续";
  }
  if (canDelay.value) {
    return `即将开始休息 · 如需收尾可点下方延迟 ${s.config.delay_minutes} 分钟`;
  }
  return `到期自动锁屏 ${s.config.break_minutes} 分钟 · ${releaseTip}`;
});

function call(cmd: string, args?: Record<string, unknown>) {
  invoke(cmd, args).catch((error) => console.error(cmd, error));
}

function togglePause() {
  call("toggle_pause");
}
function restNow() {
  call("rest_now");
}
function delayRest() {
  call("delay_rest");
}
function togglePresentation() {
  call("set_presentation", { on: !props.snap.in_presentation });
}
function enterPresentationNow() {
  call("set_presentation", { on: true });
}
function answerMeeting(meeting: boolean) {
  call("answer_meeting", { meeting });
}
function dismissDisplay() {
  call("dismiss_display_prompt");
}
</script>

<template>
  <div class="dashboard">
    <Transition name="banner-pop">
      <div v-if="snap.tv_prompt_remaining > 0" class="banner tv">
        <div class="banner-top">
          <div class="banner-head">{{ tvHeading }}</div>
          <span class="countdown-badge">{{ snap.tv_prompt_remaining }}s</span>
        </div>
        <p>{{ snap.tv_prompt_remaining }} 秒后将自动进入演示模式，到点不强制锁屏。</p>
        <div class="banner-progress">
          <div class="banner-progress-bar" :style="{ width: `${tvProgress}%` }"></div>
        </div>
        <div class="banner-actions">
          <button class="primary purple" @click="enterPresentationNow">
            立即进入演示 ({{ snap.tv_prompt_remaining }}s)
          </button>
          <button @click="dismissDisplay">暂不进入</button>
        </div>
      </div>
    </Transition>

    <Transition name="banner-pop">
      <div v-if="snap.meeting_prompt" class="banner warn">
        <div class="banner-head">你现在在会议中吗？</div>
        <p>检测到麦克风或摄像头被占用，但没有发现已知会议 App。回答一次后会记住。</p>
        <div class="banner-actions">
          <button class="primary" @click="answerMeeting(true)">是，在会议中</button>
          <button @click="answerMeeting(false)">不是</button>
        </div>
      </div>
    </Transition>

    <section class="hero-card">
      <div class="ring-wrap">
        <svg class="ring" viewBox="0 0 120 120">
          <circle class="track" cx="60" cy="60" r="52" />
          <circle
            class="bar"
            :class="tone"
            cx="60"
            cy="60"
            r="52"
            :stroke-dasharray="circle"
            :stroke-dashoffset="circle * (1 - pct)"
          />
        </svg>
        <div class="ring-center">
          <div class="time">{{ centerTime }}</div>
          <div class="label">{{ centerLabel }}</div>
        </div>
      </div>

      <div class="status-line">
        <span class="tag" :class="statusTone">
          <span class="dot"></span>
          {{ snap.status_text }}
        </span>
        <span v-if="snap.in_meeting" class="tag subtle">会议</span>
        <span v-if="snap.in_presentation" class="tag purple">演示</span>
        <span v-if="snap.tv_display" class="tag purple" :title="snap.tv_name ?? '外接电视'">
          外接电视
        </span>
        <span
          v-else-if="snap.workstation_display"
          class="tag subtle"
          title="已锁定工位显示器，不自动切换演示模式"
        >
          工位屏 · {{ snap.external_displays.length }}
        </span>
        <span v-else-if="snap.external_display" class="tag subtle">外接屏</span>
        <span v-if="snap.idle_seconds > 60 && snap.phase !== 'break'" class="tag subtle">
          空闲 {{ Math.floor(snap.idle_seconds / 60) }} 分
        </span>
      </div>

      <p class="guide-tip">{{ nextGuide }}</p>
    </section>

    <div class="stats">
      <button class="stat" title="查看专注统计" @click="emit('navigate', 'stats')">
        <b>{{ Math.round(snap.today_focus_seconds / 60) }}</b>
        <span>今日专注（分）</span>
      </button>
      <button class="stat" title="查看休息统计" @click="emit('navigate', 'stats')">
        <b>{{ snap.today_break_count }}</b>
        <span>完成休息</span>
      </button>
      <button class="stat" title="查看延迟统计" @click="emit('navigate', 'stats')">
        <b>{{ snap.today_delay_count }}</b>
        <span>今日延迟</span>
      </button>
    </div>

    <div class="actions-grid" :class="{ single: snap.phase === 'break' }">
      <button v-if="snap.phase !== 'break'" class="btn primary" @click="restNow">
        立即休息
      </button>
      <button v-if="snap.phase !== 'break'" class="btn" @click="togglePause">
        {{ snap.phase === "paused" ? "恢复专注" : "暂停计时" }}
      </button>
      <button v-if="snap.phase === 'break'" class="btn break-lock" disabled>
        休息中 · {{ fmt(snap.break_remaining) }}
      </button>
      <button
        class="btn"
        :class="{ active: snap.in_presentation, span: !canDelay && snap.phase !== 'break' }"
        @click="togglePresentation"
      >
        {{ snap.in_presentation ? "退出演示模式" : "开启演示模式" }}
      </button>
      <button v-if="canDelay" class="btn delay" @click="delayRest">
        延迟 {{ snap.config.delay_minutes }} 分（剩 {{ snap.delay_left }}）
      </button>
    </div>

    <Transition name="banner-pop">
      <div v-if="snap.queued" class="queued-note">
        {{
          snap.in_presentation
            ? "演示结束后 3 分钟开始休息，不会打断演示。"
            : "会议结束后 3 分钟自动锁屏休息。"
        }}
      </div>
    </Transition>

    <div class="footnote">
      <span>{{ fmtMinutes(snap.today_focus_seconds) }} 专注</span>
      <span>⌘⇧P 暂停 · ⌘⇧D 演示 · ⌘⇧B 休息</span>
    </div>
  </div>
</template>

<style scoped>
.dashboard {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.banner {
  border-radius: var(--radius-card);
  padding: 12px 14px;
  font-size: 11px;
  line-height: 1.5;
  border: 1px solid transparent;
  box-shadow: var(--shadow-soft);
}

.banner.warn {
  background: var(--amber-soft);
  border-color: rgba(217, 119, 6, 0.26);
}
.banner.purple,
.banner.tv {
  background: var(--purple-soft);
  border-color: rgba(124, 58, 237, 0.28);
}

.banner-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.banner-head {
  font-weight: 650;
  font-size: 12.5px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.countdown-badge {
  flex: none;
  font-size: 10.5px;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--bg-elevated);
  color: var(--purple);
}

.banner p {
  margin: 4px 0 9px;
  color: var(--text-dim);
}

.banner-progress {
  height: 4px;
  border-radius: var(--radius-pill);
  background: rgba(124, 58, 237, 0.16);
  overflow: hidden;
  margin-bottom: 10px;
}

.banner-progress-bar {
  height: 100%;
  border-radius: var(--radius-pill);
  background: linear-gradient(90deg, var(--purple), var(--accent));
  transition: width 0.85s var(--ease-smooth);
}

.banner-actions {
  display: flex;
  gap: 8px;
}

.banner-actions button {
  font-size: 11.5px;
  font-weight: 550;
  padding: 6px 13px;
  border-radius: var(--radius-pill);
  background: var(--bg-elevated);
  border: 1px solid var(--line);
}

.banner-actions button:hover {
  background: var(--bg-hover);
}

.banner-actions button.primary {
  background: var(--accent);
  border-color: transparent;
  color: #fff;
}
.banner-actions button.primary:hover {
  background: var(--accent-hover);
}
.banner-actions button.primary.purple {
  background: var(--purple);
}
.banner-actions button.primary.purple:hover {
  background: var(--purple-hover);
}

.hero-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  background: var(--bg-card);
  border: 1px solid var(--line);
  border-radius: 20px;
  padding: 16px 14px 14px;
  box-shadow: inset 0 1px 0 var(--inner-highlight);
}

.ring-wrap {
  position: relative;
  width: 176px;
  height: 176px;
}

.ring {
  width: 176px;
  height: 176px;
  transform: rotate(-90deg);
}

.track {
  fill: none;
  stroke: var(--line);
  stroke-width: 8.5;
}

.bar {
  fill: none;
  stroke: var(--accent);
  stroke-width: 8.5;
  stroke-linecap: round;
  filter: drop-shadow(0 0 6px var(--accent-soft));
  transition:
    stroke-dashoffset 0.85s var(--ease-smooth),
    stroke 0.35s var(--ease-smooth),
    filter 0.35s var(--ease-smooth);
}
.bar.green {
  stroke: var(--green);
  filter: drop-shadow(0 0 6px var(--green-soft));
}
.bar.amber {
  stroke: var(--amber);
  filter: drop-shadow(0 0 6px var(--amber-soft));
}
.bar.purple {
  stroke: var(--purple);
  filter: drop-shadow(0 0 6px var(--purple-soft));
}
.bar.dim {
  stroke: var(--text-dim);
  filter: none;
}

.ring-center {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
}

.time {
  font-size: 34px;
  font-weight: 350;
  letter-spacing: 0.8px;
  font-variant-numeric: tabular-nums;
  line-height: 1.05;
}

.label {
  font-size: 10.5px;
  color: var(--text-dim);
  letter-spacing: 0.3px;
}

.status-line {
  display: flex;
  justify-content: center;
  gap: 6px;
  flex-wrap: wrap;
}

.tag {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 10.5px;
  font-weight: 550;
  padding: 4px 10px;
  border-radius: var(--radius-pill);
  background: var(--accent-soft);
  color: var(--accent);
  transition:
    background-color 0.25s var(--ease-smooth),
    color 0.25s var(--ease-smooth);
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}

.tag.green {
  background: var(--green-soft);
  color: var(--green);
}
.tag.amber {
  background: var(--amber-soft);
  color: var(--amber);
}
.tag.purple {
  background: var(--purple-soft);
  color: var(--purple);
}
.tag.dim,
.tag.subtle {
  background: var(--bg-elevated);
  color: var(--text-dim);
  border: 1px solid var(--line);
}

.guide-tip {
  margin: 2px 0 0;
  font-size: 10.5px;
  line-height: 1.45;
  color: var(--text-dim);
  text-align: center;
  padding: 5px 10px;
  border-radius: 10px;
  background: var(--bg-elevated);
  width: 100%;
}

.stats {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}

.stat {
  background: var(--bg-card);
  border: 1px solid var(--line);
  border-radius: 14px;
  padding: 10px 6px;
  display: flex;
  flex-direction: column;
  gap: 3px;
  align-items: center;
  box-shadow: inset 0 1px 0 var(--inner-highlight);
}

.stat:hover {
  background: var(--bg-elevated);
  border-color: var(--line-strong);
  transform: translateY(-1px);
  box-shadow: var(--shadow-soft);
}

.stat b {
  font-size: 18px;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
}

.stat span {
  font-size: 9.5px;
  color: var(--text-dim);
}

.actions-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
}

.actions-grid.single {
  grid-template-columns: 1fr;
}

.btn {
  min-height: 38px;
  font-size: 12px;
  font-weight: 550;
  padding: 9px 12px;
  border-radius: var(--radius-control);
  background: var(--bg-elevated);
  border: 1px solid var(--line);
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.btn.span {
  grid-column: 1 / -1;
}

.btn:hover:not(:disabled) {
  background: var(--bg-hover);
  border-color: var(--line-strong);
  transform: translateY(-1px);
}

.btn.primary {
  background: var(--accent);
  border-color: transparent;
  color: #fff;
  box-shadow: 0 6px 16px var(--accent-soft);
}

.btn.primary:hover:not(:disabled) {
  background: var(--accent-hover);
  box-shadow: 0 8px 20px var(--accent-soft);
}

.btn.active {
  background: var(--purple-soft);
  color: var(--purple);
  border-color: rgba(124, 58, 237, 0.34);
}

.btn.active:hover:not(:disabled) {
  background: rgba(124, 58, 237, 0.2);
}

.btn.delay {
  color: var(--amber);
  background: var(--amber-soft);
  border-color: rgba(217, 119, 6, 0.24);
}

.btn.break-lock {
  background: var(--green-soft);
  color: var(--green);
  border-color: rgba(22, 163, 74, 0.24);
}

.btn:disabled {
  opacity: 0.85;
  cursor: default;
  transform: none;
}

.queued-note {
  font-size: 10.5px;
  color: var(--amber);
  background: var(--amber-soft);
  border-radius: 12px;
  padding: 8px 12px;
  text-align: center;
  line-height: 1.5;
}

.footnote {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  font-size: 9.5px;
  color: var(--text-dim);
  border-top: 1px solid var(--line);
  padding-top: 9px;
}

.banner-pop-enter-active,
.banner-pop-leave-active {
  transition:
    opacity 0.24s var(--ease-smooth),
    transform 0.26s var(--ease-smooth);
}

.banner-pop-enter-from,
.banner-pop-leave-to {
  opacity: 0;
  transform: translateY(-6px) scale(0.98);
}
</style>
