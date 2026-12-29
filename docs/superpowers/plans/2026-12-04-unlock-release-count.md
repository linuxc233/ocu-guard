# 强制休息解锁次数配置 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 强制休息"连续解锁 N 次解除"的 N 加入系统配置：0 = 禁止解除，默认 3，范围 0..=10。

**Architecture:** 沿现有配置链路（models.rs `Config` → db.rs settings JSON → types.ts `defaultConfig` → SettingsView.vue 表单）增加 `unlock_release_count` 字段；engine.rs 用配置值替换硬编码常量 `ESCAPE_UNLOCK_THRESHOLD`。

**Tech Stack:** Rust (Tauri 2, serde, rusqlite), Vue 3 + TypeScript。

**Spec:** `docs/superpowers/specs/2026-12-04-unlock-release-count-design.md`

## Global Constraints

- 字段名统一为 `unlock_release_count`（Rust / TS / UI 一致）。
- 语义：`0` 禁止提前解除；`1`..`10` 为解除所需连续解锁次数；默认 3。
- 兼容旧配置 JSON：字段缺省时必须反序列化为 3（`#[serde(default = ...)]`）。
- 项目不是 git 仓库：跳过所有 commit 步骤，不要自行 `git init`。

## Review Focus

- 旧 settings JSON 缺少 `unlock_release_count` → 反序列化不得失败，值取 3（Task 1 测试 pin）。
- 设为 0 后连续解锁任意多次都不得解除休息（Task 1 测试 pin）。
- `escape_threshold_reached` 边界：阈值 1 时第 1 次解锁即解除（Task 1 测试 pin）。
- UI 输入清空产生 NaN / 超范围值 → 提交后由 `normalized()` clamp 到 0..=10，前端不额外校验。
- 文案随配置动态变化：0 时显示"必须休满"提示，>0 时显示对应次数（Task 2 步骤覆盖）。

---

### Task 1: 后端 — Config 字段与引擎解锁阈值

**Files:**
- Modify: `src-tauri/src/models.rs`（`Config` 结构、`Default`、`normalized`）
- Modify: `src-tauri/src/engine.rs:12`（删除常量）、`engine.rs:403`（调用点）、`engine.rs:525-543`（`release_break_early` 文案）、`engine.rs:863-884`（`escape_threshold_reached` 与测试）

**Interfaces:**
- Consumes: 现有 `Config::normalized()`、`self.cfg`（engine 持有的配置字段名）、`self.relocks: u32`。
- Produces: `Config.unlock_release_count: u32`（serde default 3）；`escape_threshold_reached(relocks: u32, threshold: u32) -> bool`（threshold 0 恒 false）。

- [ ] **Step 1: 写失败测试**

将 `engine.rs` 测试模块替换为：

```rust
#[cfg(test)]
mod tests {
    use super::escape_threshold_reached;

    #[test]
    fn zero_threshold_never_releases() {
        assert!(!escape_threshold_reached(0, 0));
        assert!(!escape_threshold_reached(5, 0));
    }

    #[test]
    fn threshold_one_releases_on_first_unlock() {
        assert!(escape_threshold_reached(0, 1));
    }

    #[test]
    fn threshold_three_keeps_old_behavior() {
        assert!(!escape_threshold_reached(0, 3));
        assert!(!escape_threshold_reached(1, 3));
        assert!(escape_threshold_reached(2, 3));
        assert!(escape_threshold_reached(3, 3));
    }
}
```

并在 `db.rs` 的 `config_roundtrip_and_stats` 测试（`src-tauri/src/db.rs:225`）中追加断言：保存/加载 `Config` 后 `unlock_release_count` 保持不变；再断言一段不含该字段的旧 JSON `{"work_minutes":40}` 反序列化后 `unlock_release_count == 3`。

- [ ] **Step 2: 运行测试确认失败**

Run: `cd src-tauri && cargo test escape_threshold_reached && cargo test config_roundtrip`
Expected: 编译失败（函数签名不符 / 字段不存在）。

- [ ] **Step 3: 实现**

1. `models.rs`：`Config` 增加
   `#[serde(default = "default_unlock_release_count")] pub unlock_release_count: u32,`；
   文件内加 `fn default_unlock_release_count() -> u32 { 3 }`；
   `Default` 实现加 `unlock_release_count: 3`；
   `normalized()` 加 `self.unlock_release_count = self.unlock_release_count.clamp(0, 10);`
   （顺序放在 `delay_quota` 之后）。
2. `engine.rs`：删除 `const ESCAPE_UNLOCK_THRESHOLD: u32 = 3;`；
   `fn escape_threshold_reached(relocks: u32, threshold: u32) -> bool { threshold > 0 && relocks + 1 >= threshold }`；
   调用点改为 `if escape_threshold_reached(self.relocks, self.cfg.unlock_release_count) {`；
   `release_break_early` 中日志改为
   `log::info!("break released after {} consecutive unlocks", self.cfg.unlock_release_count);`，
   通知标题不变，正文改为
   `format!("连续解锁 {} 次，本次休息记为未完成，下一轮将重新计时。", self.cfg.unlock_release_count)`。

- [ ] **Step 4: 运行测试确认通过**

Run: `cd src-tauri && cargo test`
Expected: 全部 PASS（含新增 3 个测试与 roundtrip 断言）。

- [ ] **Step 5: 构建校验**

Run: `cd src-tauri && cargo clippy -- -D warnings`
Expected: 无警告。

（无 git 仓库，跳过 commit）

---

### Task 2: 前端 — 设置界面与类型

**Files:**
- Modify: `src/types.ts`（`Config` 接口、`defaultConfig`）
- Modify: `src/views/SettingsView.vue:129-145`（"每日延迟额度"之后加输入框；底部提示文案）

**Interfaces:**
- Consumes: Task 1 的 `Config.unlock_release_count: u32`（后端 `update_config` 返回的 Snapshot 携带）。
- Produces: `defaultConfig.unlock_release_count = 3`。

- [ ] **Step 1: 更新类型与默认值**

`src/types.ts`：`Config` 接口加 `unlock_release_count: number;`（放在 `delay_quota` 之后）；
`defaultConfig` 加 `unlock_release_count: 3,`（同样位置）。

- [ ] **Step 2: 更新设置界面**

`SettingsView.vue`：在"每日延迟额度"与其后的"每次延迟（分钟）"之间插入：

```html
<label>
  <span>休息解除解锁次数（次，0 为必须休满）</span>
  <input v-model.number="form.unlock_release_count" type="number" min="0" max="10" />
</label>
```

底部提示（原 `engine.rs` 对应的静态文案，`SettingsView.vue:144-146`）改为动态：

```html
<p class="hint">
  <template v-if="form.unlock_release_count > 0">
    强制休息中连续解锁 {{ form.unlock_release_count }} 次会自动解除本次强制休息，本次休息记为未完成。
  </template>
  <template v-else>设为 0：必须休满休息时长，不可提前解锁解除。</template>
</p>
```

- [ ] **Step 3: 类型检查与构建**

Run: `npx vue-tsc --noEmit && npm run build`
Expected: 无错误。

（无 git 仓库，跳过 commit）
