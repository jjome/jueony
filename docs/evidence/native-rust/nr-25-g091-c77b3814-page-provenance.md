# G091 메뉴 수정 기준 재검증과 후속 쪽 경계

제품 기준은 `c77b3814e8590d90191c8d26ae54126ee706ff06`이다. 메뉴가 수정된 소스에서 검수 오버레이 없이 고정 엔진 `14adbbf83c779371`과 Rust 1.93.1 GNU로 현재 래퍼·앱 라이브러리·Win32 하니스를 빌드했다. 준비 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`다. 255개 패치 해시를 체크아웃과 대조했다. 캐시 엔진 아카이브 SHA-256은 `6f1f623b018c80662c640d778f94a429ca0e4eed2f26a4977432fd72561927a5`다.

v3는 복구 대상 bytes와 선택 소유 주소·범위·텍스트 해시를 묶는다. 캡처 당시 쪽은 기록하지 않는다. 다시 조판해 현재 쪽을 찾을 수 있어도 같은 주소가 예전과 같은 쪽에 있었는지는 그 정보만으로 정할 수 없다. 따라서 기존 두 쪽의 제한을 유지한다. 전체 쪽 탐색이나 포맷 변경은 필요하지 않다.

새 시험은 두 fixture의 앞 문단에 있는 페이지 나누기 하나만 토글한다. 양형식으로 내보내고 재열면 같은 소유 주소와 텍스트를 가진 유일한 직접 Rectangle이 두 번째 쪽에서 세 번째 쪽으로 이동한다. 두 v3 기록에 같은 선택을 담는다. 격리 Win32 창에서 두 쪽 fixture의 범위는 복원되고, 세 쪽 fixture는 첫 쪽의 안전한 상태로 열린다. 실제 다음 쪽 메뉴로 세 번째 쪽으로 이동해 같은 개체를 직접 클릭해도 이전 범위가 나타나지 않아야 한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native --no-run
$base = 'window::window_tabs_test::window_table_caption_test'
& $testExe --exact "${base}::draft_second_page_text_box_survives_forced_restart" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_text_box_rejects_ambiguous_second_page_and_non_direct_owners" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_text_box_roundtrips_only_the_verified_dirty_selection" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_twin_text_boxes_restore_only_the_verifiable_selected_owner" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_text_box_rejects_repaginated_third_page_with_same_owner" --nocapture --test-threads=1
```

첫 명령은 Cargo 재현용이다. 실제 검사는 읽기 전용 잠금 의존성 캐시를 사용한 직접 rustc 빌드에서 수행했다. 합성 파일과 임시 프로필만 사용했다.

기준 하니스 SHA-256은 `8152fae92dde61edfa3ed9829c6645e58f7ef07cc98cc2e64cd368ac85e8e448`다. 두 번째 쪽 강제 종료·재실행 24.56초, 중복·회전·그룹 거절 9.70초, 단일 글상자 34.85초, 같은 값의 첫 쪽 쌍 31.97초로 각각 통과했다. HWP·HWPX 두 원본의 SHA-256은 강제 종료 전후 동일했다.

같은 기준의 N014 정상 저장본 `twin_textbox_selection_restores_only_for_the_selected_owner`도 13.23초에 통과했다. 새 쪽 이동 검사는 하니스 SHA-256 `504b6557ef066abb32c3bc56b86c0d7e8975b75723b4a86490cadb6c2a67303d`에서 16.14초에 통과했다.

```text
Hwp: same owner/text/range remained valid after pagination, but selection was refused on the third page
Hwpx: same owner/text/range remained valid after pagination, but selection was refused on the third page
```
