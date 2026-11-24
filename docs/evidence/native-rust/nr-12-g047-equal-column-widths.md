# NR-12 G047 HWPX 열 너비 같게

기준은 `35045e6c`다. 한 쪽 일반 HWPX 본문 표에서 F5로 연속한 두 열 이상을 첫 행부터 마지막 행까지 선택한 뒤 **선택한 열 너비 같게**를 실행한다. 통합 후보의 명령 ID는 1596이다. 편집기로 열린 HWPX와 기존 셀 여백 포트가 판독하는 단순 격자를 대상으로 한다.

기존 열 너비 조절 엔진에 모든 셀의 변경량을 한 번에 전달한다. 선택 열의 기존 HWPUNIT 합을 선택 열 수로 나눈 몫을 각각 배정하고 나머지는 문서의 왼쪽 열부터 1씩 배정한다. 결과에 양수 내용 폭이 없거나 공통 너비와 셀 너비 합이 맞지 않으면 적용하지 않는다. 편집 전후에 한 쪽의 완전한 격자를 확인한다. 행 높이·비선택 열·여백·본문·서식·다른 개체를 모델에서 대조하고, 크기가 바뀐 셀의 줄 배치를 허용한다. 편집기·문서 버전·파일·쪽·선택을 기존 크기 기능과 같은 방식으로 다시 확인한다.

격리 Win32 픽스처는 2행 4열 HWPX다. 오른쪽 아래에서 왼쪽 위로 선택한 세 열은 `[5000, 6200, 6802]`에서 `[6001, 6001, 6000]`으로 바뀌었다. 두 행 모두 선택 열의 합은 `18002` HWPUNIT였고, 선택 밖 첫 열은 `6001`이었다. 선택 표시, 행 표시 높이, 셀 내용 및 HWPX 사본의 저장 모델과 렌더링을 확인했다. 한 번의 Undo/Redo로 왕복했으며, 불완전한 행 선택, 잘못된 공통 너비 합, 병합 표, 중첩 표 및 다른 탭으로 넘긴 이전 편집 대상을 거절했다. 최초 파일과 검사용 복제 입력의 바이트도 대조했다.

## Windows 재현

Windows GNU Rust 테스트 바이너리를 검증된 로컬 고정 엔진 캐시로 만들고, 비활성 Win32 데스크톱과 worktree 내부 폐기 프로필에서 실행했다.

```powershell
$qa = 'build/rhwp-wrap/g047'
& "$qa/editor.exe" native_hwpx_equal_columns native_table_cell_size_modal native_table_default_padding native_hwpx_cell_padding native_hwpx_table_size_axes nested_horizontal_span_menus win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
```

Cargo에서 같은 필터를 쓰려면 `cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g047/cargo --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests` 뒤에 `--`와 위 필터·옵션을 붙인다.

격리 Win32 **7건 통과, 실패 0건**. 준비 엔진 `51a97fdb577378f1`의 패치 SHA-256 254건이 모두 일치했다. 로그는 `build/rhwp-wrap/g047`의 `prepared.log`, `build.log`, `relink.log`, `win32.log`에 있다. HWP는 기존 크기·병합 회귀에서 실행했다. 새 균등화는 HWPX 전용이며 Agent 경로, 독립 한컴 한글, 물리 입력, 전체 Cargo 및 일반 릴리스는 이번 범위에서 실행하지 않았다.
