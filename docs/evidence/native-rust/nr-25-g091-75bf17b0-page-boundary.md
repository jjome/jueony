# G091 복구 글상자의 쪽·개체 경계

기준은 `75bf17b0604677a9967e21e98986f4761db447a7`다. 양형식의 합성 문서에 같은 값의 독립 Rectangle 두 개를 서로 다른 쪽에 배치한다. 파일을 다시 열어 조판한 뒤 본문 소유 주소와 실제 쪽을 확인한다.

같은 문서 ID의 복구 엔트리를 두 번째 글상자가 수정된 최신 리비전으로 갱신한다. v3에서 읽은 선택의 소유 주소·텍스트 해시와 두 번째 쪽의 직접 Rectangle을 확인한다. Win32에서 복구 직후 첫 쪽에 글상자 선택이 없고, 첫 쪽의 다른 소유자와 두 번째 쪽의 원 소유자를 직접 선택해 P 모달을 열어도 이전 범위가 적용되지 않는지 확인한다. 별도의 v3 레코드에 회전 Rectangle과 그룹 소유 주소를 넣어 두 경우 모두 본문을 열 수 있지만 개체 포커스를 가져오지 않는지 확인한다.

v3 선택은 본문 문단과 컨트롤 주소, 범위, 텍스트 해시를 담는다. 개별 선택에 대한 독립적인 페이지 인덱스 필드는 없다. 따라서 시험은 인덱스 바이트 변조 대신 조판된 두 번째 쪽의 실제 주소와 시작 쪽의 불일치를 사용한다. 현재 최초 쪽 제한과 스키마를 유지한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native --no-run
& $windowTests --exact window::window_tabs_test::window_table_caption_test::draft_text_box_rejects_verified_owner_outside_first_page --nocapture --test-threads=1
& $windowTests --exact window::window_tabs_test::window_table_caption_test::draft_text_box_roundtrips_only_the_verified_dirty_selection --nocapture --test-threads=1
& $windowTests --exact window::window_tabs_test::window_table_caption_test::draft_twin_text_boxes_restore_only_the_verifiable_selected_owner --nocapture --test-threads=1
```

첫 명령은 Cargo 재현용이다. 실제 하니스는 Rust 1.93.1 GNU 도구와 준비 엔진 `51a97fdb577378f1`의 오프라인 캐시로 직접 빌드했다. 준비 매니페스트의 패치 SHA-256 254개를 대조했다. 쪽 경계 검사는 실제 Win32 창에서 검증된 레코드를 복구 포트로 직접 열고, P 속성 모달의 범위를 읽는다. 기존 단일·쌍 회귀는 강제 종료와 재시작을 사용한다.

세 테스트 모두 종료 코드 0을 반환했다. 새 쪽 경계는 3.40초, 단일 글상자는 12.96초, 첫 쪽 쌍은 15.25초였다. 하니스 SHA-256은 `55de7ed4ef144f59cdd64d9e446a27e2f51fc46b15da95b27604f122e42d77df`다.

```text
Hwp: latest v3 second-page owner did not attach on either page; rotated and grouped owners remained unselected
Hwpx: latest v3 second-page owner did not attach on either page; rotated and grouped owners remained unselected
```
