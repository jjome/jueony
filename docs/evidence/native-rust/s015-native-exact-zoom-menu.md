# S015 네이티브 확대율 직접 지정

기준 `66b8af9b9201f8765ac59a1ceddaa1ee705c5771`. 기존 쪽·폭 맞춤과 Ctrl+휠·숫자패드의 15~300% 클램프는 별도 검증돼 있다. 그 입력은 상대 배율 조작이므로 173% 같은 값을 직접 지정하는 메뉴를 추가했다.

보기의 **확대율 지정…**에서 기존 모달과 `ZoomPercent`를 재사용한다. 15~300 정수만 적용하고 취소·잘못된 값·바뀐 탭이나 버전에는 적용하지 않는다. 문서 편집 이력과 저장 스키마는 유지한다. 문서별 보기는 기존 전환·닫기 경로에서 저장한다.

정확 표적 `window::window_tabs_test::s015_native_zoom_menu_accepts_exact_percent_and_preserves_cancel`은 HWP/HWPX에서 메뉴와 실제 모달로 173%를 지정하고 301% 거절 및 취소, 쪽 맞춤 복귀, 리비전과 원본 바이트 보존을 검사한다. 정적 변경 검사만 통과했다. 전체 링크 및 격리 HWND 실행은 검수 순번 이후다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native s015_native_zoom_menu_accepts_exact_percent_and_preserves_cancel -- --test-threads=1 --nocapture
```
