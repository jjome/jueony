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

테스트는 파일 메뉴에 등록된 실제 ID로 숨김 창에 `WM_COMMAND`를 보낸다. 두 형식의 재열기에서 2단과 간격, 첫 쪽 오른쪽 단에 배치된 본문 및 인접 가로 용지 구역의 조판을 확인한다. 모달 상태에서 명령이 차단되고 적용 후 캐럿이 유지되는지, 메뉴 Undo/Redo와 같은 값 재적용 시 리비전도 검사한다. 합류 검증 로그는 `build/rhwp-wrap/nr-13-columns-join-hidden_win32_equal_columns_menu.log`에 있다. 1단 되돌리기 메뉴와 개별 단 폭·간격 입력은 별도 기능 범위다.
