# 强制休息解锁次数加入系统配置 — 设计

日期：2026-12-04
状态：已批准（用户确认"开始执行"）

## 意图

"眼睛护士"（ocu-guard）强制休息期间连续解锁 N 次自动解除本次休息，N 目前硬编码
为 3（`src-tauri/src/engine.rs` 的 `ESCAPE_UNLOCK_THRESHOLD`）。将其作为系统配置项，
可在设置界面调整。

## 目标

- 解锁解除次数可在设置页修改，持久化，重启后生效。
- 通知与提示文案中的次数随配置动态变化。

## 非目标

- 不改动解锁检测机制本身（relocks 计数逻辑不变）。

## 方案考虑

1. **沿现有配置链路加字段（选定）** — `Config` 结构加 `unlock_release_count`，
   复用 db/settings JSON 存储、SettingsView 表单，与其它配置项完全一致。
2. 独立 settings key 存储 — 与现有"config 整体一份 JSON"的存储模式冲突，无收益。
3. 编译期常量 + 环境变量覆盖 — 不符合"系统配置"需求，无 UI。

## 设计

语义：`unlock_release_count` 为**解除所需的连续解锁次数**；`0` 表示禁止提前解除，
必须休满休息时长。默认 3，范围 `0..=10`。

1. `src-tauri/src/models.rs`
   - `Config` 增加 `pub unlock_release_count: u32`，
     `#[serde(default = "default_unlock_release_count")]` 兼容旧 JSON。
   - `Default` 中取 3；`normalized()` 中 `clamp(0, 10)`。
2. `src-tauri/src/engine.rs`
   - 删除 `ESCAPE_UNLOCK_THRESHOLD` 常量；`escape_threshold_reached` 接收阈值参数，
     阈值为 0 时恒返回 false（禁止解除）。
   - `release_break_early` 中日志与通知文案使用动态次数。
3. `src/types.ts`
   - `Config` 接口与 `defaultConfig` 增加 `unlock_release_count: 3`。
4. `src/views/SettingsView.vue`
   - "休息设置"分组增加数字输入框「休息解除解锁次数（次）」（min 0 / max 10），
     放在"每日延迟额度"附近；值为 0 时提示文案显示"设为 0 表示必须休满，不可提前解除"。
   - 底部提示文案由写死的"3"改为读取表单值。
5. 测试：`engine.rs` 单元测试覆盖不同阈值（含 0 = 禁止、1 = 一次即解除）。

## 交给实现者的细节

- 字段命名与文案措辞按上述执行；输入框位置放在"每日延迟额度"附近。
