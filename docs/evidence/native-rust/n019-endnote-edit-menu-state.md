# NR-11 N019 본문 미주 메뉴 상태

기준 `b223cf92f`. 편집 팝업의 본문 미주 명령은 고정 활성 상태였지만 실행 경로는 현재 탭의 화면에 보이는 본문 미주 표시를 요구한다. 새로 열리는 팝업에서 기존 대상 조회와 보호 상태를 대조한다. 직접 명령도 보호 상태를 확인하고, 확인창이 닫힌 뒤 문서 탭과 쓰기 보호를 다시 검사한다. 표 셀 미주 읽기·탐색, 단축키, 기존 명령 ID와 확인창은 그대로 사용한다.

아래 Win32 표적은 합성 HWP와 HWPX의 실제 메뉴 플래그를 읽고 보이는 미주, 숨은 표시, 다른 탭, 루트 보호와 해제 상태를 대조한다. 보호 상태에서 직접 WM_COMMAND를 보내도 원래 리비전과 파일을 보존해야 한다. 기존 실제 미주 확인창 표적은 승인·취소 대조로 유지한다. Cargo 및 HWND 실행은 공유 슬롯 조율에 따라 수행하지 않았다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_footnote_test::n019_endnote_edit_menu_follows_visible_owner_tab_and_protection -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_footnote_test::native_body_endnote_modal_restores_owner_and_caret_in_both_formats -- --exact --test-threads=1
```
