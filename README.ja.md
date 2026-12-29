<div align="center">

# ocu-guard

**強制ロック休憩・会議検知・外部テレビ自動プレゼンモードに対応した、軽量・プライバシー重視の macOS メニューバーアプリ。**

[English](./README.md) | [简体中文](./README.zh-CN.md) | **日本語** | [한국어](./README.ko.md)

[![Platform](https://img.shields.io/badge/platform-macOS%2012%2B-black?logo=apple)](https://github.com/linuxc233/ocu-guard/releases)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%20v2%20%2B%20Rust%20%2B%20Vue%203-24C8DB)](https://v2.tauri.app/)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](./LICENSE)

</div>

---

## 概要

`ocu-guard` は、長時間のデスクワークや開発作業から目と姿勢を守る macOS 常駐アプリです。設定した集中時間が経過すると macOS ネイティブ機能で自動的に画面をロックして休憩を促しつつ、オンライン会議やテレビへの投影・プレゼン中は邪魔しないよう自動で配慮します。

**Rust（Tauri v2）** と **Vue 3** で構築されており、完全オフライン・省リソースで動作します。

## 主な機能

- **画面ロックによる確実な目の休憩**
  - 設定した作業時間（デフォルト：作業 `40 分` / 休憩 `3 分`）に達すると、自動的に Mac を画面ロックします。
  - **緊急解除のロック解除回数**を設定可能（デフォルトは連続 `3` 回の解除で早期終了、`0` に設定すると休憩完了まで解除不可）。
  - ワンクリックで切り替えられるリズムプリセット（`標準 40/3分`、`ポモドーロ 25/5分`、`集中開発 50/5分`）と 1 日の延期回数設定に対応。
- **スマート会議検知**
  - **CoreAudio**（マイク）、**CoreMediaIO**（カメラ）、**NSWorkspace**（Zoom / Teams / Tencent Meeting / Feishu / DingTalk / WeChat などの前面アプリ）から会議中を自動判定。
  - 会議中は休憩を自動で保留し、会議終了の 3 分後に休憩を開始します。
  - 未知のアプリがマイク・カメラを使用している場合は一度だけ確認し、回答をローカルに記憶します。
- **外部テレビ単体接続時の 5 秒自動プレゼンモード & ワークステーション画面ロック**
  - **CoreGraphics** と **CoreDisplay** の情報（テレビフラグ、アンダースキャン対応、AirPlay、製品名、物理サイズ）を組み合わせて、テレビと通常の PC モニターを判別します。
  - **外部ディスプレイが 1 台のみでテレビと判定された場合**（ワークステーション登録済み機器を除く）のみ、フローティング通知と **5 秒カウントダウン**を表示し、キャンセルされなければ自動的にプレゼンモードへ切り替えます。
  - 通常の PC モニターやデュアルモニター環境では通知も自動切替も行いません。
  - **ハードウェアコードによる作業用モニター登録**：設定画面からワンクリックで EDID ハードウェアコード（`vendor:model:serial`）を登録可能。テレビを取り外したり作業用デュアルモニターへ戻すと、自動開始されたプレゼンモードは自動で解除されます。
- **離席・座りすぎ検知**
  - 操作がない場合はタイマーを自動一時停止し、長時間の離席でサイクルをリセットします。
  - 座りすぎ防止リマインダーで定期的なストレッチを促します。
- **ローカル統計 & なめらかな UI**
  - 過去 7 日間・30 日間・6 ヶ月間の集中 / 休憩 / 会議統計を、高速な SQLite 一括集計で表示します。
  - 丸みのある macOS 半透明デザイン、滑らかなトランジション、初回ガイド、リアルタイム状態ガイドを搭載。
- **省リソース・高セキュリティ**
  - パネル非表示時や画面ロック時の適応型ポーリング、CoreAudio 問い合わせ統合、トレイアイコンキャッシュ、イベント駆動の統計更新により CPU・電力消費を最小化。
  - **100% オフライン動作（通信・テレメトリ一切なし）。**
  - 厳格な CSP と所有者限定パーミッション（ディレクトリ `0700`、SQLite DB `0600`）を適用。

## ダウンロード & インストール

1. [GitHub Releases](https://github.com/linuxc233/ocu-guard/releases/latest) から最新の macOS 用 `.dmg`（Apple Silicon 向け `ocu-guard_0.1.0_aarch64.dmg`）をダウンロードします。
2. `.dmg` を開き、**`ocu-guard.app`** を **`Applications`** フォルダへドラッグします。
3. **初回起動時の注意（未署名オープンソースビルド）**：
   macOS の Gatekeeper による警告が表示された場合は、ターミナルで以下のコマンドを実行して検疫属性を解除してください：
   ```bash
   xattr -cr /Applications/ocu-guard.app
   ```

> **動作環境：** macOS 12.0 以降。配布バイナリは Apple Silicon（`aarch64`）向けです。Intel Mac の場合はソースコードからビルドしてください。

## グローバルショートカット

| ショートカット | 動作 |
| :--- | :--- |
| `⌘ ⇧ P` | 集中タイマーの一時停止 / 再開 |
| `⌘ ⇧ D` | プレゼンモードの切り替え |
| `⌘ ⇧ B` | 今すぐ休憩を開始 |

## ソースからのビルド

### 必要環境
- macOS 12+ および Xcode Command Line Tools
- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) 1.77+

### コマンド

```bash
# フロントエンド依存関係のインストール
npm install

# 開発モードで起動
npm run tauri dev

# 型チェック・ビルドおよび Rust テスト
npm run build
cd src-tauri && cargo test

# リリース用 .app / .dmg のビルド
npm run build:release
```

生成物：
- `src-tauri/target/release/bundle/macos/ocu-guard.app`
- `src-tauri/target/release/bundle/dmg/ocu-guard_<version>_aarch64.dmg`

## プライバシー & セキュリティ

- すべてのデータは `~/Library/Application Support/com.ocuguard.app/ocu-guard.db` に所有者限定権限（`0600`）でローカル保存されます。
- 外部サーバーへの送信やトラッキングは一切行いません。
- 設定画面の「データ消去」は履歴と会議判定メモリのみを削除し、リズム設定やワークステーション画面登録は保持されます。

## ライセンス

[MIT License](./LICENSE) の下で公開されています。
