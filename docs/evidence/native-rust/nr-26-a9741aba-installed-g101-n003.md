# NR-26 a9741aba 설치본 G101·N003 독립 검수

작업 17 · Windows x64 GNU Rust 1.93.1

고정 제품 `a9741abaf109d03f29804e6949d8295a74478a87`을 Git 아카이브로 펼쳤다. 준비 엔진 `51a97fdb577378f1`의 패치 254개와 두 엔진 준비 스크립트의 입력 지문을 대조했다. 이전 독립 검수의 오프라인 캐시를 전용 경로로 복사했다.

## 재현

이 작업의 로그와 실행 영수증은 `build/task17/a9741aba`에 있다. 준비된 아카이브에서 Rust 1.93.1과 LLVM MinGW로 `cargo build --release --locked --offline --target x86_64-pc-windows-gnu --jobs 2 --lib --bins`를 실행한다. 고정 패키징 스크립트에 `-IncludeCommandLine -IncludeWorkspaceCommandLine`을 전달한다. 설치는 각각의 폐기 Windows Known Folder에서 직렬로 검수한다. [도구 환경](nr-26-release-checkpoint-probe.md) · [N045 합성 키트](nr-25-main-62f0c52a-policy-install.md)

```powershell
& ./scripts/Verify-NativeInstalledBookmarkMenu.ps1 @menuArgs `
  -DocumentApprovalMenus -BookmarkDeleteMenu -PrimarySplitMenu
& ./scripts/Verify-NativeInstalledRecoverySchemas.ps1 @recoveryArgs -IntegritySchema
```

두 실행기에 고정 패키지의 설치 편집기 SHA-256과 추적된 HWP·HWPX 합성 문서를 사용한다. 복구 실행기는 스키마 1·2·3을 각각 주입하고 미리 계산한 SHA-256을 대조한다. 스키마 3 변조는 올바른 봉투에서 표시 이름의 마지막 바이트만 바꾸며 기존 다이제스트를 유지한다. N003은 배포 메뉴 등록을 조회한다. 모델 요청은 실행하지 않는다.

## 정규 릴리스와 실제 설치

정규 빌드, N045 설치 CLI·GUI와 메뉴 조회가 모두 종료 0이었다. 합성 N045 키트의 정책·원본 해시 보존, 변조·누락 자산과 미선언 목적지의 거절을 확인했다. 실제 설치 GUI에서 HWP와 HWPX에 각각 **N003 가로 병합 셀 분할 제안 1614**가 있었다. 파일은 정상 종료 후 바이트가 유지됐다.

| 제품·엔진·배포 증거 | SHA-256 |
| --- | --- |
| `checkpoint.tar` | `18a41d7ed9db0ee31a9ad49ea1be30f23cd444053abd269a5c324c056eac43f2` |
| 엔진 준비 매니페스트 | `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97` |
| 편집기 실행 파일 | `be735a2553cce8d3cc47fb00ef468bda064113f9deb0a5674a61c759c9c41d47` |
| 문서 CLI | `a236573bfa6791091b221e62cc85c6b38b56d44f372e138e4753aae6f3c7e48e` |
| 업무 CLI | `c9563984cf9a59884c22e36928ab2a11dbf2cfcbaa6bdcddfa6ed8716070bc0a` |
| 패키지 매니페스트 | `bc69d4a66a81e8b34e912baf3eb70f7c82549d9940271acaf5ab8e85dc4cc06b` |
| `release.log` | `c51b8aa38af2e22bd6201eb65e510154eb88f9407b04e0431e53b8794fd7076e` |
| `n045-cli.log` | `780b4507fa867acae0485f78277e36f06cb74c8c6b0b52e06643b23db55d182f` |
| `n045-gui.log` | `f265157f8e7aa09535635500b758b4551ae6663e3edaf2a135193e20f73faedb` |
| `installed-menu.log` | `8dfbfaf292c0787eb8248caeb3a8305e5182afa97f602a8ff64a8b231704474c` |

## 설치본 G101 무결성·복구

정상 HWP·HWPX 각각 스키마 1·2·3 **6/6** 복구, 새 이름 저장, 설치 CLI의 2쪽 확인, 실제 GUI 재열기와 종료를 확인했다. 형식마다 세 스키마의 저장 사본 SHA-256이 일치했다. 스키마 3 표시 이름 변조는 두 형식에서 모두 시작 복구 후보에서 제외됐고 원래의 변조 바이트를 보존했다. 검수용 설치 payload만 제거했으며 패키지·인접 파일·원본·저장 사본과 정상 및 변조 스냅샷 해시를 유지했다.

첫 실행은 HWP 변조 초안의 복구 후보 제외를 확인한 뒤 주 창이 닫히지 않아 종료 1이었다. 재실행에서는 프로세스의 주 창 핸들을 갱신하고 검수 대상 HWND와 일치하는 것을 확인한 뒤 닫았다. 별도 폐기 프로필에서 전체 실행이 종료 0이었다.

- `installed-recovery.log` SHA-256 `81cfa17147b01a080237c20144ed048b195f7d3bd46b6dc738eabfcce4d28af8`
- `installed-recovery-retry.log` SHA-256 `8199f8a9492ac1ce060b064c9a0cdafcd4b0fea9411f59643187585e96d5626a`

## 미실행

실제 모델 계정·기관망, 한글 2024, 물리 입력·인쇄, 클린 Windows 및 사용자 설치는 `NOT_RUN`이다. 최종 출시는 실환경 검수 대기다.
