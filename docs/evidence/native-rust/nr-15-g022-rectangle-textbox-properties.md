# NR-15 · G022 Rectangle 및 글상자 P 키 회귀

기준 `e1215f1b`. 기존 속성 키와 도형·글상자 제품 코드를 유지했다. 직속 Rectangle의 실제 읽기 전용 속성창은 조판 경계의 너비 96.00 DIP, 높이 48.00 DIP를 표시한다. 글상자의 기존 속성창은 텍스트 편집기이며, 실제 편집 컨트롤이 선택한 소유자의 원문을 보여주는지 읽어 확인한다. 같은 형식 재열기에서 글상자의 조판 경계와 소유자가 편집 전과 일치해야 한다.

기존 합성 HWP·HWPX의 그룹 글상자, 표 및 일반 본문 클릭 보호를 유지했다. 회전한 동일 글상자 합성 시료를 각 형식으로 저장하고 해당 위치에서 P 키가 글상자나 사각형 속성으로 연결되지 않는지 확인한다. 기존 정상 글상자 승인·취소와 저장·재열기·Undo를 함께 실행한다. 도형 형태나 임의 채움, 새 속성 기능을 추가하지 않았다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_selected_textbox_modal_recovers_both_formats -- --test-threads=1 --nocapture
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_basic_rectangle_paints_owner_bounds_in_both_formats -- --test-threads=1 --nocapture
```

위 명령은 재현용이다. 실제로는 Windows GNU Rust 1.93.1로 현재 소스를 빌드하고 공식 255패치 엔진 `14adbbf83c779371`의 확인된 오프라인 바이너리와 의존성을 링크했다. 산출물·폐기용 프로필·로그는 `build/g022-rectangle-textbox`에 둔다. 전체 Cargo와 외부 한글 검증은 실행하지 않았다.

격리 Win32 표적 2건 통과. 글상자(5.19초)와 직속 Rectangle(1.03초)에서 각각 HWP·HWPX를 실행했다. 실행 로그는 build/g022-rectangle-textbox/native_selected_textbox_modal_recovers_both_formats.log 및 native_basic_rectangle_paints_owner_bounds_in_both_formats.log다.
