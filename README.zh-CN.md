<div align="center">

# ocu-guard

**一款轻量、隐私优先的 macOS 菜单栏护眼应用：强制锁屏休息、会议自动顺延、单台外接电视自动进入演示模式。**

[English](./README.md) | **简体中文** | [日本語](./README.ja.md) | [한국어](./README.ko.md)

[![Platform](https://img.shields.io/badge/platform-macOS%2012%2B-black?logo=apple)](https://github.com/linuxc233/ocu-guard/releases)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%20v2%20%2B%20Rust%20%2B%20Vue%203-24C8DB)](https://v2.tauri.app/)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](./LICENSE)

</div>

---

## 项目简介

`ocu-guard` 专为长时间面对屏幕的开发者与办公人群打造：专注满设定时长后自动调用 macOS 原生接口锁屏护眼，同时具备会议感知与外接电视识别能力，在开会或投屏演示时不打断你的节奏。

项目基于 **Rust（Tauri v2）** 与 **Vue 3** 构建，完全本地运行、零联网，并针对后台常驻做了深度低功耗与低内存优化。

## 核心特性

- **强制锁屏护眼休息**
  - 工作满设定时长（默认 `40 分钟`专注 / `3 分钟`休息）自动触发原生锁屏。
  - 支持自定义**休息解除解锁次数**（默认连续解锁 `3` 次可应急提前解除；设为 `0` 则必须休满不可跳过）。
  - 设置页内置一键节奏预设（`标准护眼 40/3分`、`番茄专注 25/5分`、`深度开发 50/5分`）与每日延迟额度。
- **智能会议防打扰**
  - 结合 **CoreAudio**（麦克风）、**CoreMediaIO**（摄像头）与 **NSWorkspace**（前台会议软件，内置 Zoom、Teams、腾讯会议、飞书、钉钉、微信等）自动识别会议状态。
  - 会议期间到点自动顺延休息，会议结束后 3 分钟再开始锁屏护眼。
  - 遇到未知应用占用音视频时弹窗询问一次并本地记住。
- **单台外接电视 5 秒自动演示 & 工位显示器编码锁定**
  - 融合 **CoreGraphics** 与 **CoreDisplay** 多维信号（电视模式标志、Underscan、AirPlay、设备名称与物理尺寸），准确区分电视与普通桌面显示器。
  - **仅当外接屏幕只有 1 台且识别为电视**（且不在工位锁定列表内）时，弹出置顶提示浮窗并开始 **5 秒倒计时**；5 秒未取消则自动进入演示模式（到点仅角落轻提示，不强制锁屏）。
  - 普通外接显示器或工位多屏不弹窗、不发通知、不切换演示模式。
  - **硬件编码锁定工位屏**：在设置页可一键按 EDID 硬件编码（`vendor:model:serial`）锁定工位显示器；断开电视或插回工位双屏时，自动退出由电视触发的演示模式。
- **空闲与久坐感知**
  - 离开键鼠超过阈值自动暂停计时，长时间离开后自动重置本轮专注。
  - 定时发送温和久坐提醒，提示起身活动。
- **本地统计与柔和圆润界面**
  - 支持近 7 天、近 30 天、近 6 个月趋势统计，采用批量聚合查询秒级渲染。
  - 圆润毛玻璃视觉、柔顺过渡动画、首次使用速览引导以及实时场景提示。
- **低资源占用与安全隐私**
  - 面板隐藏与锁屏时自动降频轮询、合并音频设备查询、缓存托盘位图、事件驱动刷新统计，显著降低后台 CPU 唤醒与电量消耗。
  - **100% 本地运行，零遥测、不联网。**
  - 启用严格 CSP 策略，本地数据目录自动设为 `0700`、SQLite 数据库文件设为 `0600`（仅当前用户可读）。

## 下载与安装

1. 前往 [GitHub Releases](https://github.com/linuxc233/ocu-guard/releases/latest) 下载最新 macOS 安装包（Apple Silicon 请下载 `ocu-guard_0.1.0_aarch64.dmg`）。
2. 双击打开 `.dmg`，将 **`ocu-guard.app`** 拖入 **`Applications（应用程序）`** 文件夹。
3. **首次打开说明（开源未公证签名版本）**：
   如 macOS 提示“无法验证开发者”或“已损坏”，请在终端执行一次以下命令移除隔离属性后重新打开：
   ```bash
   xattr -cr /Applications/ocu-guard.app
   ```

> **系统要求：** macOS 12.0 及以上。预构建安装包适用于 Apple Silicon（M 系列芯片）；Intel Mac 用户可按下方步骤从源码快速构建。

## 全局快捷键

| 快捷键 | 功能 |
| :--- | :--- |
| `⌘ ⇧ P` | 暂停 / 恢复专注计时 |
| `⌘ ⇧ D` | 开启 / 退出演示模式 |
| `⌘ ⇧ B` | 立即开始休息 |

## 从源码构建

### 环境要求
- macOS 12+ 与 Xcode Command Line Tools
- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) 1.77+

### 构建命令

```bash
# 安装前端依赖
npm install

# 开发模式运行
npm run tauri dev

# 前端类型检查与构建 + Rust 单元测试
npm run build
cd src-tauri && cargo test

# 打包发布版 .app 与 .dmg 安装包
npm run build:release
```

构建产物位于：
- `src-tauri/target/release/bundle/macos/ocu-guard.app`
- `src-tauri/target/release/bundle/dmg/ocu-guard_<version>_aarch64.dmg`

## 隐私与安全

- 所有统计与配置保存在本机 `~/Library/Application Support/com.ocuguard.app/ocu-guard.db`，权限自动限制为 `0600`。
- 不包含任何数据上报、埋点或网络请求。
- 设置页中的「清空数据」仅清除历史统计与会议识别记忆，不会重置你的节奏配置和工位屏锁定列表。

## 开源协议

基于 [MIT License](./LICENSE) 开源。
