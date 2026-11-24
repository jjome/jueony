# NR-13 · A040 구역 다단

`section_columns(section)`와 `set_section_columns(section, count, gap)`는 한 구역의 동일 너비, 왼쪽에서 오른쪽으로 진행하는 일반 단을 읽고 설정한다. 구역 번호는 0부터 시작하고 간격은 HWPUNIT이다. 단이 하나일 때 입력 간격은 0이다. 같은 설정은 `Ok(false)`를 반환한다. 변경 시 원래 용지와 여백, 리소스, 다른 구역을 검증한다.

Windows GNU 테스트에서 단 수와 간격을 두 형식으로 저장·재열기하고 오른쪽 단에 실제 본문이 있는지 확인했다. 단일 단으로 복귀, 인접 구역 쪽 레이아웃, 잘못된 간격 입력 시 바이트 보존도 검사했다. [쪽 나누기 검증](nr-13-page-break.md)의 직접 빌드 방식으로 전용 테스트 1개와 전체 래퍼 테스트 44개가 통과했다. 로그는 `build/rhwp-wrap/nr-13-columns-cache.log` 및 `build/rhwp-wrap/nr-13-wrapper-all-columns-cache.log`에 있다.

대상은 첫 문단에 단 정의가 하나 있고 일반 본문만 있는 가로쓰기 구역이다. 비균등 단, 단 구분선 편집과 독립 한글 비교는 후속 범위다.

## Win32 용지 명령 후보

`184af208` 기준 파일 메뉴의 **같은 너비 2단 (간격 12pt)** 명령은 ID 1511을 사용한다. 현재 본문 캐럿이 속한 구역에 2단과 1,200 HWPUNIT 간격을 적용한다. 구역 합치기 1508, 문단 스타일 1509와 기존 글꼴 ID를 유지한다. 파일 모달 처리 중 들어온 명령은 변경 없이 소비된다.

편집기 공개 API `section_columns(version, section)`와 `set_section_columns(version, section, count, gap)`은 0부터 시작하는 구역 번호와 HWPUNIT 간격을 사용한다. 실제 변경은 리비전과 Undo 항목을 하나 만들며, 같은 설정은 현재 리비전을 유지한다. 메뉴는 2단 프리셋으로 범위를 제한한다.

```powershell
cargo test --offline --locked -j 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-fast --bin jueony-editor-native hidden_win32_equal_columns_menu
```

테스트는 파일 메뉴에 등록된 실제 ID로 숨김 창에 `WM_COMMAND`를 보낸다. 두 형식의 재열기에서 2단과 간격, 첫 쪽 오른쪽 단에 배치된 본문 및 인접 가로 용지 구역의 조판을 확인한다. 모달 상태에서 명령이 차단되고 적용 후 캐럿이 유지되는지, 메뉴 Undo/Redo와 같은 값 재적용 시 리비전도 검사한다. 합류 검증 로그는 `build/rhwp-wrap/nr-13-columns-join-hidden_win32_equal_columns_menu.log`에 있다.

## 1단으로 되돌리기

파일 메뉴의 **1단으로 되돌리기**는 ID 1514를 사용한다. 기존 구역 단 설정 포트에 단 수 1과 간격 0을 전달한다. 같은 값에서는 현재 리비전과 캐럿을 유지한다. 변경 시 Undo는 이전 2단과 간격을 복원한다. `0a6e7e73`과 `f34a0f3a`를 통합한 대조 기준은 `4329bdca`다. HWP와 HWPX에서 2단 → 1단 → Undo → Redo, 구역 경계 명령과 재열기를 검사한다. 개별 단 폭·간격 입력은 별도 기능 범위다.

합류 후보의 숨김 Win32에서 다단 1개, 구역 나누기·합치기 2개, 메뉴 ID 1개가 통과했다. 로그는 `build/rhwp-wrap/nr-13-one-column-join-hidden-*.log`에 있다. 격리 데스크톱 옵션은 `CreateDesktopW`의 접근 거부(0x80070005)로 테스트 본문에 진입하지 못했다.

## 구역 단 설정 대화상자

파일 메뉴의 **구역 단 설정...**은 이 통합에서 ID 1517이다. 현재 구역 설정을 `단 수, 간격` 형식으로 표시한다. 입력은 단 수 1–255와 간격 0–32767 HWPUNIT 범위의 정수이며, 1단의 간격은 0이다. 래퍼가 실제 본문 너비를 검증한다. 취소하거나 값이 잘못되면 변경 없이 돌아오고, 적용은 대화상자를 열 때의 구역·리비전·캐럿을 다시 확인한다. 개별 폭 입력은 범위 밖이다.

합류 기준 `2162ff69`에서 기존 2단 명령과 그림 크기 명령(1514)을 유지했다. 격리 데스크톱의 `section_columns_dialog_discovers_current_values` 테스트는 HWP와 HWPX 각각에서 초기값, 취소, 잘못된 조합과 본문 너비 초과, 2단·900 HWPUNIT 적용, 같은 값 재적용과 Undo를 검사했다. 별도 파일에 저장해 다시 열고 오른쪽 단 본문과 인접 구역의 용지·조판을 비교했다. 원본 파일 바이트와 취소 시 리비전이 유지됐다. 대화상자와 메뉴 ID 회귀가 각각 통과했다. 로그는 `build/rhwp-wrap/nr-13-columns-dialog-join-disk.log`와 `build/rhwp-wrap/nr-13-columns-dialog-join-ids.log`에 있다.
