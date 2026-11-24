# 3af018a7 네이티브 Windows 다섯 기능 통합

2026-11-24 · 기준 `3af018a7` · 전용 브랜치 `codex/jueony-02-integrate-20261124-2129`

| 범위 | 입력 | 통합 |
| --- | --- | --- |
| NR-10 G119 단일 문단 HTML 붙여넣기 | `24f0f15b` | `0bcfdee1` |
| NR-12 G049 HWPX 행 균등 | `2cc72815` | `6cc00818` |
| NR-11 A013 문단 번호 모양 복제 | `11c6165c` | `f8b65738` |
| NR-15 G022 사각형 겹침·배율 | `d52679ec` | `3fd04351` |
| NR-22 N037 승인 자료 인용·N045 정책 | `6adff826` | `08af1025` |

행 균등과 번호 복제의 ID 1597 충돌을 `5b37c84d`에서 해결했다. 새 행 균등은 1597, 번호 복제는 1598이다. 첫 쪽 PNG 배경 1591, 새 기본 문단 번호 1595, 열 균등 1596의 실제 Win32 등록도 확인했다. 제품 소스는 `5b37c84db35ac4d359fac017425eef4332d6a97b`, 단축키 검사를 추가한 검증 소스는 `f31fcc40a45941f853dd677b0d9b6332b329ff47`이다.

## 격리 Windows

시험 기능을 켠 Win32 테스트는 **41개 필터 통과**, 래퍼는 **2건 통과**했다. 로그는 `build/rhwp-wrap/integration-2129`의 `win32-status.log`, `win32/<그룹>/<필터>/test.log`, `desktop-retry-status.log`, `desktop-retry/<필터>/test.log`, `wrapper.log`에 있다.

| 검사 | 결과 |
| --- | --- |
| HTML 및 일반 붙여넣기 | 합성 CF_HTML을 Ctrl+V로 전달. HWP/HWPX에서 역방향 선택, Unicode·굵기·커서·저장 재열기, 단일 Undo/Redo. 과대·손상·복합 자료, 표 셀·여러 문단 및 틀린 UTF-8 범위를 거절. 래퍼는 텍스트와 굵기를 적용한 뒤 늦은 검증을 실패시켜 두 형식의 바이트와 서식 리소스를 복원했다. |
| HWPX 행 균등과 저장 | F5 범위·나머지 배분·내용 높이·Undo/Redo, 비선택 행/열·공통 높이·같은 형식 원본 보존. 기존 열 균등과 양형식 크기 모달도 통과. 별도 Win32 저장 검사에서 손실 거절, 같은 형식 새 파일 저장 및 읽기 전용 원본 보호를 확인했다. |
| 번호 복제 | 두 형식에서 원본 정의를 보존하고 별도 복제본 적용, 한 단계 Undo, 기존 번호 생성·개요 수준·메뉴 등록. |
| Direct2D와 PNG | 두 형식·두 배율에서 겹친 개체 우선, 떨어진 사각형의 픽셀과 클릭, 선 경계 및 캐시. PNG 배경 승인·다시 그리기·저장 재열기와 별도 COM 선택기의 선택·취소. |
| 인용·N045·이전 전송 | 합성 자료의 정확한 발췌와 승인된 범위, 다른 파일·업무 제외, 수정·취소·정책 거절의 무전송. 실제 WinHTTP 루프백의 OpenAI/Gemini, 기존 OpenAI 본문 재작성과 A018 시험·내부 책갈피 승인 통과. |
| 실제 Win32 키 이벤트 | Ctrl+Shift+M/R로 기존 요청·재작성 흐름을 열어 전송/오래된 업무 차단 회귀 확인. Enter·Shift+Enter·조합 메시지, Word Delete, 특수 공백/하이픈, 중첩 셀 F5도 확인. |

직접 실행한 기본 하니스에서 COM PNG 선택기 케이스가 `-1073740771 (0xC000041D)`로 종료했다. 동일한 제품 코드와 격리 테스트 트리를 기존 전용 CreateProcess 데스크톱 실행기로 재검사해 통과했다. 이 실행기는 새 비활성 데스크톱에 자식 프로세스를 놓고 각 필터에 폐기 프로필을 준다. 제품 선택기 코드는 수정하지 않았다.

일반 릴리스의 PE 파일과 두 기능을 켠 시험 PE의 UTF-16 데이터를 양쪽 바이트 정렬로 비교했다. 일반 PE에는 행 균등·번호 복제 문구가 있고 A018 시험 문구는 없었다. 시험 PE에는 세 문구가 모두 있었다. 실제 Win32 메뉴 등록 테스트가 기본·시험 구성의 ID 900과 디스패치 여부도 검사한다. `menu-pe.log`에 실행 파일 해시와 비교 결과가 있다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 패치 254개 이름·해시를 확인했다. 오프라인 로컬 도구 및 이 worktree의 이전 검증 Cargo 캐시를 사용했다. 프로필과 로그는 통합별 별도 경로에 있다.

```powershell
$common = '--release','--offline','--locked','--target','x86_64-pc-windows-gnu',
  '--jobs','2','--manifest-path','apps/editor-native/Cargo.toml',
  '--target-dir','build/rhwp-wrap/integration-2029/target'
& $fixedCargo build @common --lib --bins
& $fixedCargo test @common --all-targets --no-fail-fast -- --test-threads=1
& $fixedCargo test @common --bin jueony-editor-native --no-run --features native-isolated-desktop-tests,model-loopback-tests
```

`build-featured.ps1`은 실제 표적 바이너리의 컴파일 경로다. `run-win32.ps1`에서 필터별 `--exact --test-threads=1 --nocapture`와 필요한 `--ignored`를 기록한다. 정규 빌드는 종료 0이고 세 제품 실행 파일을 생성했다. 로그는 `release.log`다.

전체 오프라인 Cargo도 종료 0이었다. 상위 56개 타깃에서 419건 통과, 실패 0건, 기본 제외 28건이다. 자식 프로세스의 중간 요약은 합산하지 않았다. `cargo-targets.json`에 타깃별 집계를 기록했다.

COM 재시도는 이전 로컬 검수의 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/shutdown-private-launcher.ps1`을 불러와 `[JueonyDesktopRun]::Run`으로 격리했다. 자식의 임시 프로필에서 `editor-keys.exe native_background_png_picker_selects_and_cancels_on_private_desktop --test-threads=1 --nocapture`를 실행한다. 각 전용 실행기의 테스트 이름은 `desktop-retry/<범위>/test.log`에 있다.

| 로그 | SHA-256 |
| --- | --- |
| `release.log` | `2c8a863321fb49a3e5758799ca008776c2207964e2f3737cb79632db69ac3f6f` |
| `win32-status.log` | `f9b39278d27de83b626957e7691f15a8a131997b5d83d1eb7184b4a30b678491` |
| `desktop-retry-status.log` | `d487f3ac1bf094cf4c408ae56129c3ef8f3d42a14eb45059fcfca5c61d871c8f` |
| `menu-pe.log` | `d4caca937b612aab9d6e158ee193415f7d285fb84b802704d49031d99351768f` |
| `wrapper.log` | `2eac87ddb93967bb4340d623ebcdc53bec78689af2cbc54de13b18ca3c378af6` |
| `cargo-all.log` | `676e728d5ed906b67a21a602e0bf32c0a821bc1acfd9146576d2bd1e1e30d6a8` |

현재 사용자 클립보드나 물리 두벌식, 외부 URI·실계정/기관망은 검증에 쓰지 않았다. 실제 물리 클립보드는 독립 스테이션의 이전 `0x80070005 (ACCESS_DENIED)` 이후 미실행이다. HTML은 한 문단 일반 텍스트와 굵기로 제한된다. 범용 HTML/CSS·RTF 서식, 실제 클립보드 생산 앱 호환과 N045 실제 설치 패키지는 이번 검증 범위 밖이다.
