# 03cbb1a7 Windows 네 기능 통합

2026-11-24 · 전용 브랜치 `codex/jueony-02-integrate-20261124-2029` · 기준 `03cbb1a7698836b32f0c14f672184f64c6a6fde0`

| 기능 | 입력 후보 | 통합 커밋 |
| --- | --- | --- |
| NR-10 G119 일반 텍스트 붙여넣기 보호 | `c3d5be3b` | `6de41795` |
| NR-11 A012 새 기본 문단 번호 | `74e629cf` | `4fcfcbde` |
| NR-18 G099 머리말·꼬리말 방향 선택 | `3585e94b` | `b4c69f79` |
| NR-23 본문 문단 가운데 정렬 레시피 | `135d2354` | `028d3d82` |

네 커밋은 충돌 없이 적용됐다. 검증한 제품 트리는 `028d3d82d680fb04d916b36c15bbed199fb49eda`다. Windows x64 GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`을 사용했다. 체크아웃 패치 254개의 이름과 SHA-256이 기존 준비 매니페스트와 일치했다. 출력과 임시 프로필은 이 worktree의 `build/rhwp-wrap/integration-2029` 아래에 두었다.

## 격리 Windows

`native-isolated-desktop-tests,model-loopback-tests`를 넣어 재컴파일한 테스트 실행 파일에서 **25건 통과**했다. 각 테스트를 별도 프로필로 실행했다. `run-win32.ps1`에 실행 명령, `win32-status.log` 및 `win32/<그룹>/<테스트>/test.log`에 종료 코드와 출력이 있다.

| 범위 | 확인한 결과 |
| --- | --- |
| 문단 번호 4건 | 새 기본 문단 번호 메뉴 1595, 기존 번호 설정 1524와 개요 수준 1594, 실제 메뉴 ID 회귀. 두 형식에서 새 정의 하나를 생성·적용하고 취소와 되돌리기를 확인했다. |
| 머리말·꼬리말 6건 | 원래 선언, 본문 복귀, 양형식 역방향 선택·접힌 캐럿과 취소 보존, 변경된 파일에서 이전 선택 거절. A022 직접 선언 삭제, A023 가운데 정렬, A024 굵게와 상속 쪽에서 본문 포커스 복귀. |
| 각주·집중 보기 3건 | 각주 모달의 소유자·캐럿, 별도 프로세스 각주 방향 선택 복원, 양형식 집중 보기 재시작. |
| 내부 책갈피 2건 | 승인·취소와 오래된 문서·캐럿·리비전·탭에서 거절. 대상 보호와 파일 재열기. |
| 자료 붙여넣기 1건 | 합성 HDROP의 HWP/HWPX/TXT/MD 승인과 검토 취소, 자료 교체·채팅/업무 변경, 복수·지원 밖 자료 등 11개 시나리오. |
| 일반 붙여넣기 8건 | BMP 한글과 UTF-16 서로게이트 쌍, 잘못된 UTF-16 및 2 MiB 제한, 두 형식의 본문·직접 편집 셀에서 실패 후 선택·캐럿·파일 바이트·Undo 보존. 성공한 Ctrl+V 이후 다시 열기와 한 번 Undo. |
| 가운데 정렬 레시피 1건 | 업무 목록 635/636으로 기록·취소·재실행, 다른 문단·탭·이전 리비전에서 보호, 양형식 결과 재열기와 한 번 Undo. |

별도 `native_header_footer.exe story_selection --test-threads=1 --nocapture`에서 2건 통과했다. 양형식 상속 선언의 원래 저장 주소 및 다른 업무의 선택 거절을 확인했다. 로그는 `story-domain.log`다. 같은 후보에서 `wrapper.exe body_paste_rolls_back_late_validation_failure_in_both_save_formats --test-threads=1 --nocapture` 1건이 통과했다. 의도한 지연 검증 실패에서 HWP/HWPX 인코딩 바이트를 되돌렸다. 로그는 `wrapper-test.log`다.

실제 Windows 클립보드는 미실행이다. 이전 격리 스테이션의 `CreateWindowStationW: 0x80070005` 이후 사용자 세션의 공유 클립보드에 접근하지 않았다. 이번 자료 입력은 합성 HDROP이고 본문 입력은 주입 텍스트와 로컬 HGLOBAL이다. HTML·RTF 서식 가져오기와 사전 렌더는 제품 미이관이며, 서식이 있는 자료에 일반 텍스트가 함께 제공되면 일반 텍스트 경로를 사용한다. 물리 두벌식, 실제 한컴과 외부 실계정은 미실행이다.

## 정규 Cargo 재현

검증된 준비 엔진을 이 worktree의 `build/rhwp-wrap/pinned-rhwp`에 복원하고 로컬 GNU Rust 1.93.1, LLVM-MinGW, 기존 오프라인 Cargo 홈을 연결한다. `LOCALAPPDATA`, `APPDATA`, `USERPROFILE`, `TEMP`, `TMP`는 테스트 전용 프로필 경로로 지정한다.

```powershell
$root = 'build/rhwp-wrap/integration-2029'
$common = '--release','--offline','--locked','--target','x86_64-pc-windows-gnu',
  '--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target-dir',"$root/target"
& $fixedCargo build @common --lib --bins
& $fixedCargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

로그는 각각 `release.log`, `cargo-all.log`이며 종료 코드는 `cargo-status.log`에 기록한다.

정규 릴리스 빌드는 종료 0이었다. 일반 제품 바이너리 세 개(`jueony-editor-native.exe`, `jueony-doc.exe`, `jueony-workspace.exe`)가 생성됐다. `release.log` SHA-256은 `0170f7293d89759116b2cb65c110fcf6bc742f66cadcce368e00c518d5ea8062`다.

전체 오프라인 Cargo는 종료 0이었다. 54개 타깃에서 414건 통과, 0건 실패, 27건 기본 제외다. 타깃별 최종 요약만 집계했고 자식 프로세스의 중간 요약은 제외했다. `cargo-all.log` SHA-256은 `12cb93cb82af10757e8605db99a7c30079c2c72996a5c2c0d026c338a8cf6983`다. 타깃별 집계는 `cargo-targets.json`이다.
