<div align="center">

# ocu-guard

**강제 화면 잠금 눈 휴식, 회의 자동 감지, 단일 외부 TV 자동 프레젠테이션 모드를 지원하는 가볍고 프라이버시 중심의 macOS 메뉴 바 앱.**

[English](./README.md) | [简体中文](./README.zh-CN.md) | [日本語](./README.ja.md) | **한국어**

[![Platform](https://img.shields.io/badge/platform-macOS%2012%2B-black?logo=apple)](https://github.com/linuxc233/ocu-guard/releases)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%20v2%20%2B%20Rust%20%2B%20Vue%203-24C8DB)](https://v2.tauri.app/)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](./LICENSE)

</div>

---

## 소개

`ocu-guard`는 장시간 컴퓨터 작업 중 눈의 피로와 거북목을 예방하기 위해 집중 시간이 끝나면 macOS 기본 잠금 기능으로 화면을 잠가 휴식을 유도하는 메뉴 바 유틸리티입니다. 동시에 온라인 회의 중이거나 TV로 프레젠테이션을 진행할 때는 방해하지 않도록 스마트하게 동작합니다.

**Rust (Tauri v2)**와 **Vue 3**로 제작되었으며, 100% 로컬에서 최소한의 CPU와 메모리만 사용하며 실행됩니다.

## 주요 기능

- **강제 화면 잠금 눈 휴식**
  - 설정한 집중 시간(기본 `40분` 집중 / `3분` 휴식)이 완료되면 자동으로 Mac 화면을 잠급니다.
  - **비상 해제 잠금 해제 횟수** 설정 지원(기본 연속 `3`회 해제 시 조기 종료, `0`으로 설정 시 휴식 완료 전 해제 불가).
  - 설정 화면에서 원클릭 리듬 프리셋(`표준 눈보호 40/3분`, `포모도로 25/5분`, `딥 워크 50/5분`)과 일일 연장 횟수 제공.
- **스마트 회의 감지**
  - **CoreAudio**(마이크), **CoreMediaIO**(카메라), **NSWorkspace**(Zoom, Teams, Tencent Meeting, Feishu, DingTalk, WeChat 등 활성 회의 앱)를 통해 회의 상태를 자동 감지합니다.
  - 회의 중에는 휴식을 자동 보류하고, 회의가 끝난 뒤 3분 후 휴식을 시작합니다.
  - 알 수 없는 앱이 마이크/카메라를 사용할 경우 한 번만 확인하고 로컬에 기억합니다.
- **단일 외부 TV 5초 자동 프레젠테이션 & 워크스테이션 모니터 잠금**
  - **CoreGraphics**와 **CoreDisplay** 신호(TV 모드 플래그, 언더스캔 지원, AirPlay, 제품명, 물리적 화면 크기)를 종합해 일반 모니터와 TV를 정확히 구분합니다.
  - **외부 디스플레이가 1대만 연결되어 있고 TV로 식별된 경우**(워크스테이션 등록 기기 제외)에만 **5초 카운트다운** 팝업을 띄우고, 취소하지 않으면 자동으로 프레젠테이션 모드로 전환합니다.
  - 일반 데스크톱 모니터나 듀얼 모니터 환경에서는 알림이나 자동 전환이 발생하지 않습니다.
  - **하드웨어 코드 기반 워크스테이션 모니터 잠금**: 설정에서 원클릭으로 EDID 하드웨어 코드(`vendor:model:serial`)를 등록할 수 있습니다. TV 연결을 해제하거나 워크스테이션 듀얼 모니터로 복귀하면 TV로 자동 진입했던 프레젠테이션 모드가 자동으로 종료됩니다.
- **자리 비움 & 오래 앉아있음 감지**
  - 키보드/마우스 입력이 일정 시간 없으면 타이머를 자동 일시정지하고, 장시간 자리 비움 시 사이클을 초기화합니다.
  - 주기적인 스트레칭 알림으로 오래 앉아있음을 예방합니다.
- **로컬 통계 & 부드러운 글래스 UI**
  - 빠른 SQLite 일괄 집계로 최근 7일, 30일, 6개월 집중/휴식/회의 추이를 즉시 확인합니다.
  - 둥글고 세련된 macOS 반투명 UI, 부드러운 전환 애니메이션, 첫 실행 빠른 가이드 및 실시간 상태 안내 제공.
- **초저전력 리소스 최적화 & 프라이버시**
  - 패널 숨김 및 화면 잠금 시 적응형 폴링, 통합 CoreAudio 조회, 트레이 아이콘 캐싱, 이벤트 기반 통계 갱신으로 백그라운드 리소스 사용을 최소화합니다.
  - **100% 오프라인 동작 — 네트워크 요청 및 원격 수집 없음.**
  - 엄격한 CSP 정책 및 소유자 전용 권한(`0700` 데이터 디렉터리, `0600` SQLite DB 파일) 적용.

## 다운로드 및 설치

1. [GitHub Releases](https://github.com/linuxc233/ocu-guard/releases/latest)에서 최신 macOS `.dmg` 설치 파일(Apple Silicon용 `ocu-guard_0.1.0_aarch64.dmg`)을 다운로드합니다.
2. `.dmg` 파일을 열고 **`ocu-guard.app`**을 **`Applications`** 폴더로 드래그합니다.
3. **최초 실행 안내 (비서명 오픈소스 빌드)**:
   macOS Gatekeeper 경고가 표시되면 터미널에서 아래 명령으로 격리 속성을 제거한 뒤 실행하세요:
   ```bash
   xattr -cr /Applications/ocu-guard.app
   ```

> **시스템 요구 사항:** macOS 12.0 이상. 사전 빌드된 설치 파일은 Apple Silicon(`aarch64`)용입니다. Intel Mac 사용자는 아래 방법으로 소스에서 직접 빌드할 수 있습니다.

## 전역 단축키

| 단축키 | 동작 |
| :--- | :--- |
| `⌘ ⇧ P` | 집중 타이머 일시정지 / 재개 |
| `⌘ ⇧ D` | 프레젠테이션 모드 전환 |
| `⌘ ⇧ B` | 즉시 휴식 시작 |

## 소스에서 빌드

### 사전 준비
- macOS 12+ 및 Xcode Command Line Tools
- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) 1.77+

### 빌드 명령어

```bash
# 프론트엔드 의존성 설치
npm install

# 개발 모드 실행
npm run tauri dev

# 프론트엔드 타입 검사·빌드 및 Rust 테스트
npm run build
cd src-tauri && cargo test

# 릴리스 .app 및 .dmg 패키지 빌드
npm run build:release
```

빌드 결과물 경로:
- `src-tauri/target/release/bundle/macos/ocu-guard.app`
- `src-tauri/target/release/bundle/dmg/ocu-guard_<version>_aarch64.dmg`

## 개인정보 보호 및 보안

- 모든 데이터는 로컬 `~/Library/Application Support/com.ocuguard.app/ocu-guard.db`에 소유자 전용 권한(`0600`)으로 저장됩니다.
- 분석 데이터 전송, 크래시 업로드, 외부 네트워크 통신을 전혀 수행하지 않습니다.
- 설정의 '데이터 초기화'는 기록 통계와 회의 앱 기억만 삭제하며, 집중 리듬 설정 및 워크스테이션 디스플레이 잠금 목록은 유지됩니다.

## 라이선스

[MIT License](./LICENSE)에 따라 배포됩니다.
