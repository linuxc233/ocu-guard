<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Hint, Snapshot } from "../types";

const snap = ref<Snapshot | null>(null);
const hint = ref<Hint | null>(null);
const offs: UnlistenFn[] = [];

const activeHint = computed(() => hint.value ?? snap.value?.hint ?? null);
const kind = computed(() => activeHint.value?.kind ?? "meeting");
const title = computed(() => activeHint.value?.title ?? "ocu-guard");
const body = computed(() => activeHint.value?.body ?? "");

const countdownSeconds = computed(() => {
  if (kind.value !== "tv_display") return null;
  return activeHint.value?.countdown_seconds ?? (snap.value?.tv_prompt_remaining || null);
});

const countdownProgress = computed(() => {
  if (kind.value !== "tv_display") return 0;
  const rem = countdownSeconds.value ?? 0;
  const total = activeHint.value?.countdown_total ?? 5;
  if (!total) return 0;
  return Math.max(0, Math.min(100, (rem / total) * 100));
});

function call(cmd: string, args?: Record<string, unknown>) {
  invoke(cmd, args).catch((error) => console.error(cmd, error));
}

onMounted(async () => {
  try {
    snap.value = await invoke<Snapshot>("get_snapshot");
    hint.value = snap.value?.hint ?? null;
  } catch (error) {
    console.error(error);
  }
  offs.push(
    await listen<Hint>("hint", (event) => {
      hint.value = event.payload;
    }),
  );
  offs.push(
    await listen<Snapshot>("state", (event) => {
      snap.value = event.payload;
      hint.value = event.payload.hint ?? null;
    }),
  );
});

onUnmounted(() => offs.forEach((off) => off()));
</script>

<template>
  <div class="hint-window" :class="kind">
    <div class="card">
      <div class="card-top">
        <div class="icon">
          <span v-if="kind === 'presentation'">◐</span>
          <span v-else-if="kind === 'confirm_meeting'">?</span>
          <span v-else-if="kind === 'tv_display'">📺</span>
          <span v-else-if="kind === 'display'">▣</span>
          <span v-else>◔</span>
        </div>
        <div class="text">
          <div class="title-row">
            <div class="title">{{ title }}</div>
            <span v-if="countdownSeconds !== null" class="countdown-pill">
              {{ countdownSeconds }}s
            </span>
          </div>
          <div class="body">{{ body }}</div>
        </div>
      </div>

      <div v-if="kind === 'tv_display'" class="progress-track">
        <div class="progress-fill" :style="{ width: `${countdownProgress}%` }"></div>
      </div>

      <div class="actions">
        <template v-if="kind === 'confirm_meeting'">
          <button @click="call('answer_meeting', { meeting: false })">不是</button>
          <button class="primary" @click="call('answer_meeting', { meeting: true })">
            是，在会议中
          </button>
        </template>
        <template v-else-if="kind === 'tv_display'">
          <button @click="call('dismiss_display_prompt')">暂不进入</button>
          <button class="primary" @click="call('set_presentation', { on: true })">
            立即进入演示<template v-if="countdownSeconds !== null"> ({{ countdownSeconds }}s)</template>
          </button>
        </template>
        <template v-else-if="kind === 'display'">
          <button @click="call('dismiss_display_prompt')">忽略</button>
          <button class="primary" @click="call('set_presentation', { on: true })">
            开启演示模式
          </button>
        </template>
        <template v-else>
          <button @click="call('dismiss_hint')">稍后</button>
          <button class="primary" @click="call('rest_now')">现在休息</button>
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.hint-window {
  display: flex;
  flex-direction: column;
  padding: 12px;
  height: 100%;
  justify-content: center;
}

.card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  background: var(--bg);
  border: 1px solid var(--line-strong);
  border-radius: 18px;
  padding: 13px 15px;
  box-shadow:
    var(--shadow-float),
    inset 0 1px 0 var(--inner-highlight);
  backdrop-filter: blur(28px) saturate(1.5);
  animation: card-enter 0.28s var(--ease-smooth);
}

@keyframes card-enter {
  from {
    opacity: 0;
    transform: translateY(-8px) scale(0.97);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}

.hint-window.presentation .card,
.hint-window.tv_display .card {
  border-color: rgba(124, 58, 237, 0.34);
}
.hint-window.meeting .card {
  border-color: rgba(217, 119, 6, 0.34);
}

.card-top {
  display: flex;
  gap: 11px;
  align-items: flex-start;
}

.icon {
  width: 32px;
  height: 32px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 14px;
  flex: none;
  margin-top: 1px;
}
.hint-window.presentation .icon,
.hint-window.tv_display .icon {
  background: var(--purple-soft);
  color: var(--purple);
}
.hint-window.meeting .icon {
  background: var(--amber-soft);
  color: var(--amber);
}

.text {
  flex: 1;
  min-width: 0;
}

.title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 3px;
}

.title {
  font-size: 13px;
  font-weight: 650;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.countdown-pill {
  flex: none;
  font-size: 10.5px;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--purple-soft);
  color: var(--purple);
}

.body {
  font-size: 11px;
  line-height: 1.48;
  color: var(--text-dim);
}

.progress-track {
  height: 4px;
  border-radius: var(--radius-pill);
  background: var(--line);
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  border-radius: var(--radius-pill);
  background: linear-gradient(90deg, var(--purple), var(--accent));
  transition: width 0.85s var(--ease-smooth);
}

.actions {
  display: flex;
  gap: 8px;
  justify-content: flex-end;
  padding-top: 2px;
}

.actions button {
  font-size: 11.5px;
  font-weight: 550;
  padding: 7px 14px;
  border-radius: var(--radius-pill);
  background: var(--bg-elevated);
  border: 1px solid var(--line);
}

.actions button:hover {
  background: var(--bg-hover);
}

.actions button.primary {
  background: var(--accent);
  border-color: transparent;
  color: #fff;
  box-shadow: 0 4px 12px var(--accent-soft);
}

.actions button.primary:hover {
  background: var(--accent-hover);
  transform: translateY(-1px);
}

.hint-window.presentation .actions button.primary,
.hint-window.tv_display .actions button.primary {
  background: var(--purple);
  box-shadow: 0 4px 14px var(--purple-soft);
}

.hint-window.presentation .actions button.primary:hover,
.hint-window.tv_display .actions button.primary:hover {
  background: var(--purple-hover);
}

.hint-window.meeting .actions button.primary {
  background: var(--amber);
  box-shadow: 0 4px 12px var(--amber-soft);
}
</style>
