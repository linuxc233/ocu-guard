<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { fmtMinutes, type Stats } from "../types";

type RangeKey = "7d" | "30d" | "6m";

const stats = ref<Stats | null>(null);
const loading = ref(false);
const rangeKey = ref<RangeKey>("7d");

const rangeDays = computed(() => {
  if (rangeKey.value === "7d") return 7;
  if (rangeKey.value === "30d") return 30;
  const now = new Date();
  const start = new Date(now.getFullYear(), now.getMonth() - 5, 1);
  return Math.max(1, Math.floor((now.getTime() - start.getTime()) / 86_400_000) + 1);
});

const rangeLabel = computed(
  () => ({ "7d": "近 7 天", "30d": "近 30 天", "6m": "近 6 个月" }[rangeKey.value]),
);

const chartTitle = computed(() => (rangeKey.value === "6m" ? "每月专注" : "每天专注"));

const chartBars = computed(() => {
  const days = stats.value?.days ?? [];
  if (rangeKey.value === "6m") {
    const months = new Map<string, number>();
    for (const day of days) {
      const key = day.date.slice(0, 7);
      months.set(key, (months.get(key) ?? 0) + day.focus_seconds);
    }
    return [...months.entries()].slice(-6).map(([key, seconds]) => ({
      key,
      label: `${Number(key.slice(5, 7))}月`,
      title: `${key} · ${fmtMinutes(seconds)}`,
      seconds,
    }));
  }
  return days.map((day, index) => ({
    key: day.date,
    label:
      rangeKey.value === "7d"
        ? shortDate(day.date)
        : index % 5 === 0 || index === days.length - 1
          ? day.date.slice(8)
          : "",
    title: `${day.date} · ${fmtMinutes(day.focus_seconds)}`,
    seconds: day.focus_seconds,
  }));
});

const maxFocus = computed(() => Math.max(60, ...chartBars.value.map((bar) => bar.seconds)));
const hasAnyFocus = computed(() => chartBars.value.some((bar) => bar.seconds > 0));
const hoveredBar = ref<{ title: string } | null>(null);

async function load() {
  loading.value = true;
  try {
    stats.value = await invoke<Stats>("get_stats", { days: rangeDays.value });
  } finally {
    loading.value = false;
  }
}

function setRange(key: RangeKey) {
  if (rangeKey.value === key) return;
  rangeKey.value = key;
  load();
}

function barHeight(seconds: number) {
  return `${Math.max(3, (seconds / maxFocus.value) * 100)}%`;
}

function shortDate(date: string) {
  return date.slice(5).replace("-", "/");
}

onMounted(load);
</script>

<template>
  <div class="stats-view">
    <div class="summary">
      <div class="card">
        <b>{{ fmtMinutes(stats?.total_focus_seconds ?? 0) }}</b>
        <span>{{ rangeLabel }}专注</span>
      </div>
      <div class="card">
        <b>{{ stats?.total_break_count ?? 0 }}</b>
        <span>完成休息</span>
      </div>
      <div class="card">
        <b>{{ fmtMinutes(stats?.total_meeting_seconds ?? 0) }}</b>
        <span>会议时长</span>
      </div>
    </div>

    <section class="panel-card">
      <div class="chart-head">
        <h3>{{ chartTitle }}</h3>
        <div class="range">
          <button :class="{ active: rangeKey === '7d' }" @click="setRange('7d')">7天</button>
          <button :class="{ active: rangeKey === '30d' }" @click="setRange('30d')">30天</button>
          <button :class="{ active: rangeKey === '6m' }" @click="setRange('6m')">6个月</button>
        </div>
      </div>
      <div class="chart">
        <div
          v-for="bar in chartBars"
          :key="bar.key"
          class="bar-col"
          :title="bar.title"
          @mouseenter="hoveredBar = bar"
          @mouseleave="hoveredBar = null"
        >
          <div class="bar-area">
            <div class="bar" :style="{ height: barHeight(bar.seconds) }"></div>
          </div>
          <span>{{ bar.label }}</span>
        </div>
      </div>
      <div class="chart-foot">
        <span>
          {{
            hoveredBar
              ? hoveredBar.title
              : hasAnyFocus
                ? `${rangeLabel}合计 ${fmtMinutes(stats?.total_focus_seconds ?? 0)}`
                : "暂无历史记录，完成首轮专注后将自动生成趋势"
          }}
        </span>
        <button class="refresh" :disabled="loading" @click="load">
          {{ loading ? "读取中…" : "刷新" }}
        </button>
      </div>
    </section>

    <section class="panel-card">
      <h3>今天</h3>
      <div class="rows">
        <div><span>专注</span><b>{{ fmtMinutes(stats?.today.focus_seconds ?? 0) }}</b></div>
        <div>
          <span>休息</span>
          <b>{{ stats?.today.break_count ?? 0 }} 次 / {{ fmtMinutes(stats?.today.break_seconds ?? 0) }}</b>
        </div>
        <div><span>会议</span><b>{{ fmtMinutes(stats?.today.meeting_seconds ?? 0) }}</b></div>
        <div><span>延迟</span><b>{{ stats?.today.delay_count ?? 0 }} 次</b></div>
        <div><span>久坐提醒</span><b>{{ stats?.today.sedentary_count ?? 0 }} 次</b></div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.stats-view {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.summary {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}

.card {
  background: var(--bg-card);
  border: 1px solid var(--line);
  border-radius: 14px;
  padding: 11px 8px;
  display: flex;
  flex-direction: column;
  gap: 3px;
  align-items: center;
  text-align: center;
  box-shadow: inset 0 1px 0 var(--inner-highlight);
}

.card b {
  font-size: 13px;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
}

.card span {
  font-size: 9.5px;
  color: var(--text-dim);
}

.panel-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
  background: var(--bg-card);
  border: 1px solid var(--line);
  border-radius: var(--radius-card);
  padding: 13px 14px;
  box-shadow: inset 0 1px 0 var(--inner-highlight);
}

.chart-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
}

h3 {
  margin: 0;
  font-size: 11px;
  font-weight: 650;
  color: var(--text-dim);
  letter-spacing: 0.4px;
}

.range {
  display: flex;
  gap: 2px;
  background: var(--bg-elevated);
  border: 1px solid var(--line);
  border-radius: var(--radius-pill);
  padding: 2px;
}

.range button {
  font-size: 10px;
  padding: 3px 9px;
  border-radius: var(--radius-pill);
  color: var(--text-dim);
  white-space: nowrap;
}

.range button.active {
  background: var(--accent);
  color: #fff;
  font-weight: 600;
}

.chart {
  display: flex;
  gap: 4px;
  height: 128px;
  background: var(--bg-elevated);
  border: 1px solid var(--line);
  border-radius: 14px;
  padding: 12px 8px 7px;
  overflow: hidden;
}

.bar-col {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  align-items: center;
}

.bar-area {
  flex: 1;
  width: 100%;
  display: flex;
  align-items: flex-end;
  justify-content: center;
}

.bar {
  width: 68%;
  max-width: 24px;
  border-radius: 999px 999px 4px 4px;
  background: linear-gradient(180deg, var(--accent), rgba(59, 130, 246, 0.42));
  transition:
    height 0.52s var(--ease-smooth),
    filter 0.2s var(--ease-smooth);
}

.bar-col:hover .bar {
  filter: brightness(1.1);
}

.bar-col span {
  font-size: 8.5px;
  color: var(--text-dim);
  white-space: nowrap;
}

.chart-foot {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: 10px;
  color: var(--text-dim);
}

.refresh {
  font-size: 10.5px;
  font-weight: 550;
  color: var(--accent);
  padding: 3px 9px;
  border-radius: var(--radius-pill);
  background: var(--accent-soft);
}

.refresh:hover:not(:disabled) {
  background: var(--bg-hover);
}

.rows {
  display: flex;
  flex-direction: column;
  gap: 7px;
  font-size: 11.5px;
}

.rows div {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.rows span {
  color: var(--text-dim);
}

.rows b {
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
</style>
