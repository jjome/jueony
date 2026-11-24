# NR-11 G036 Win32 글자 스타일 적용

기준은 `7a0db44fd2d34a26856df138eaaeaa4a2830a8cd`이며 앞선 편집기 API 커밋은 `bc06c8e18aec0196d95c1482c4b78dad51d49cd9`다.

편집 메뉴의 **글자 스타일 적용** 명령은 ID `1575`를 사용한다. 검증한 03 통합 후보에서는 셀 크기가 `1573`, 바탕쪽 위치가 `1574`다. 현재 문서의 글자 스타일 선언과 일반 본문 또는 검증된 중첩 셀 한 문단의 비어 있지 않은 선택이 있으면 항목을 활성화한다. 중첩 셀을 클릭해 캐럿을 놓은 뒤 Shift+좌우로 범위를 지정한다. 팝업이 열린 동안 셀의 경로, 위치 또는 선택 시작점이 바뀌면 G120 보호가 적용을 거절한다.

## 격리 Windows 검사

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_character_style_menu_round_trips native_formatting_dialogs_reject_stale_targets native_nested_caret_and_f5_block_restore font_menu_recent_fonts_round_trip representative_fonts_win32 body_style_menu_applies win32_menu_ids_match --nocapture --test-threads=1
```

표적 Win32 검사 7건을 통과했다. 실제 편집 메뉴의 활성화, 본문과 중첩 셀 역선택, 팝업 취소, 팝업 중 선택 이동 시의 G120 거절, 한 번 적용과 선택 유지, HWP·HWPX 저장 후 재열기와 Undo를 확인했다. 최근·대표 글꼴, 문단 스타일, 중첩 캐럿과 F5 블록 선택 회귀도 통과했다.

실행 로그는 `build/rhwp-wrap/character-style-win32.log`에 있다. 중첩 셀 텍스트의 마우스 드래그 선택과 외부 한컴 앱 비교는 이번 범위에 포함하지 않았다.
