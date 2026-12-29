<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Dashboard from "./views/Dashboard.vue";
import SettingsView from "./views/SettingsView.vue";
import StatsView from "./views/StatsView.vue";
import HintView from "./views/HintView.vue";
import type { Snapshot } from "./types";

const isHint = new URLSearchParams(location.search).get("view") === "hint";
const snap = ref<Snapshot | null>(null);
const tab = ref<"dash" | "stats" | "settings">("dash");
const showGuide = ref(false);
const unlisteners: UnlistenFn[] = [];

const GUIDE_KEY = "ocu_guard_guide_v1";

onMounted(async () => {
  if (isHint) return;
  try {
    if (!localStorage.getItem(GUIDE_KEY)) {
      showGuide.value = true;
    }
  } catch {
    // ignore storage errors
  }
  try {
    snap.value = await invoke<Snapshot>("get_snapshot");
  } catch (error) {
    console.error(error);
  }
  unlisteners.push(
    await listen<Snapshot>("state", (event) => {
      snap.value = event.payload;
    }),
  );
});

onUnmounted(() => {
  unlisteners.forEach((off) => off());
});

function hide() {
  invoke("hide_main");
}

function dismissGuide() {
  showGuide.value = false;
  try {
    localStorage.setItem(GUIDE_KEY, "1");
  } catch {
    // ignore storage errors
  }
}

function toggleGuide() {
  if (showGuide.value) {
    dismissGuide();
  } else {
    showGuide.value = true;
  }
}
</script>

<template>
  <HintView v-if="isHint" />
  <div v-else class="shell">
    <header class="topbar">
      <div class="brand" data-tauri-drag-region>
        <span class="mark" :class="{ active: snap?.in_presentation }" data-tauri-drag-region></span>
        <span data-tauri-drag-region>ocu-guard</span>
      </div>
      <nav class="nav" role="tablist">
        <button
          role="tab"
          :aria-selected="tab === 'dash'"
          :class="{ active: tab === 'dash' }"
          @click="tab = 'dash'"
        >
          面板
        </button>
        <button
          role="tab"
          :aria-selected="tab === 'stats'"
          :class="{ active: tab === 'stats' }"
          @click="tab = 'stats'"
        >
          统计
        </button>
        <button
          role="tab"
          :aria-selected="tab === 'settings'"
          :class="{ active: tab === 'settings' }"
          @click="tab = 'settings'"
        >
          设置
        </button>
      </nav>
      <button
        class="icon-btn"
        :class="{ active: showGuide }"
        title="使用引导与隐私说明"
        aria-label="使用引导与隐私说明"
        @click="toggleGuide"
      >
        ?
      </button>
      <button class="close" title="收起面板" aria-label="收起面板" @click="hide">×</button>
    </header>

    <Transition name="guide-slide">
      <section v-if="showGuide" class="guide-drawer">
        <div class="guide-head">
          <b>快速上手</b>
          <button class="guide-ok" @click="dismissGuide">知道了</button>
        </div>
        <ul class="guide-list">
          <li><b>定时锁屏护眼</b>：专注满设定时间自动锁屏休息，支持应急解锁次数配置。</li>
          <li><b>会议自动顺延</b>：识别麦克风/摄像头或会议 App，会后 3 分钟再休息。</li>
          <li><b>单台电视演示</b>：仅外接 1 台电视时弹窗 5 秒自动进演示；工位屏按编码锁定。</li>
          <li><b>本地安全隐私</b>：全部数据仅存本机私有 SQLite（600 权限），零联网。</li>
        </ul>
      </section>
    </Transition>

    <main class="content">
      <template v-if="snap">
        <Transition name="view-fade" mode="out-in">
          <Dashboard
            v-if="tab === 'dash'"
            key="dash"
            :snap="snap"
            @navigate="tab = $event"
          />
          <StatsView v-else-if="tab === 'stats'" key="stats" />
          <SettingsView
            v-else
            key="settings"
            :config="snap.config"
            :external-displays="snap.external_displays"
            :version="snap.version"
          />
        </Transition>
      </template>
      <div v-else class="loading">
        <span class="spinner"></span>
        <span>正在启动…</span>
      </div>
    </main>
  </div>
</template>

<style scoped>
.shell {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--bg);
  border: 1px solid var(--line);
  border-radius: var(--radius-shell);
  box-shadow: inset 0 1px 0 var(--inner-highlight);
  overflow: hidden;
  backdrop-filter: blur(28px) saturate(1.5);
}

.topbar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 11px 14px;
  border-bottom: 1px solid var(--line);
  flex: none;
}

.brand {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12.5px;
  font-weight: 650;
  letter-spacing: 0.2px;
}

.mark {
  width: 13px;
  height: 13px;
  border-radius: 50%;
  border: 3px solid var(--accent);
  display: inline-block;
  transition:
    border-color 0.3s var(--ease-smooth),
    box-shadow 0.3s var(--ease-smooth);
}

.mark.active {
  border-color: var(--purple);
  box-shadow: 0 0 0 3px var(--purple-soft);
}

.nav {
  display: flex;
  gap: 3px;
  margin-left: auto;
  background: var(--bg-card);
  border: 1px solid var(--line);
  border-radius: var(--radius-pill);
  padding: 3px;
}

.nav button {
  font-size: 11.5px;
  font-weight: 500;
  padding: 4px 12px;
  border-radius: var(--radius-pill);
  color: var(--text-dim);
}

.nav button:hover:not(.active) {
  color: var(--text);
  background: var(--bg-hover);
}

.nav button.active {
  background: var(--bg-elevated);
  color: var(--text);
  font-weight: 600;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
}

.icon-btn,
.close {
  width: 26px;
  height: 26px;
  border-radius: 50%;
  color: var(--text-dim);
  font-size: 13px;
  font-weight: 600;
  line-height: 1;
  display: grid;
  place-items: center;
}

.close {
  font-size: 16px;
  font-weight: 400;
}

.icon-btn:hover,
.close:hover {
  background: var(--bg-hover);
  color: var(--text);
}

.icon-btn.active {
  background: var(--accent-soft);
  color: var(--accent);
}

.guide-drawer {
  flex: none;
  margin: 10px 14px 0;
  padding: 11px 13px;
  border-radius: 15px;
  background: var(--bg-card);
  border: 1px solid var(--line-strong);
  box-shadow: var(--shadow-soft);
}

.guide-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 7px;
  font-size: 12px;
}

.guide-ok {
  font-size: 10.5px;
  font-weight: 600;
  padding: 3px 10px;
  border-radius: var(--radius-pill);
  background: var(--accent-soft);
  color: var(--accent);
}

.guide-ok:hover {
  background: var(--accent);
  color: #fff;
}

.guide-list {
  margin: 0;
  padding-left: 15px;
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 10.5px;
  line-height: 1.48;
  color: var(--text-dim);
}

.guide-list b {
  color: var(--text);
  font-weight: 600;
}

.guide-slide-enter-active,
.guide-slide-leave-active {
  transition:
    opacity 0.22s var(--ease-smooth),
    transform 0.24s var(--ease-smooth);
}

.guide-slide-enter-from,
.guide-slide-leave-to {
  opacity: 0;
  transform: translateY(-6px);
}

.content {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 15px 16px 16px;
}

.loading {
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  color: var(--text-dim);
  font-size: 12px;
}

.spinner {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  border: 2.5px solid var(--line);
  border-top-color: var(--accent);
  animation: spin 0.8s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.view-fade-enter-active,
.view-fade-leave-active {
  transition:
    opacity 0.2s var(--ease-smooth),
    transform 0.22s var(--ease-smooth);
}

.view-fade-enter-from {
  opacity: 0;
  transform: translateY(6px);
}

.view-fade-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}
</style>
