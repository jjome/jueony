# G091 두 번째 쪽의 직접 글상자 미저장 복구

기준 `f2734e6de57a2dc97aa5427df538c9be3c9c6331`. 정상 선택은 v3의 검증된 소유 주소와 텍스트 해시를 사용한다. 두 쪽 문서에서 첫 쪽에 같은 주소가 없고, 두 번째 쪽의 유일한 직접 Rectangle이 기존 복원 요건을 만족해야 한다. 소유 문단 또는 같은 구역의 바로 다음 문단 시작 캐럿이 조판상 두 번째 쪽에 있어야 한다. 인라인 Rectangle이 든 본문은 캐럿 조회가 거절될 수 있어 바로 다음 문단까지 확인한다. 페이지와 범위를 검증한 같은 리비전에만 캐럿과 개체 포커스를 게시한다. 회전·그룹·중복 후보나 조판 불일치는 시작 쪽에 남는다.

합성 HWP·HWPX에서 두 번째 쪽의 글상자와 본문을 바꾼 후 v3가 발행되면 테스트 전용 작성 프로세스를 강제 종료한다. 새 프로세스의 Win32 복구 확인창을 승인하고 같은 소유 주소, 두 번째 쪽, 본문 캐럿과 P 속성 모달의 선택 방향을 읽는다. 원본 SHA-256이 바뀌지 않았는지 비교한다. 두 번째 쪽에 글상자가 두 개인 최신 v3와 회전·그룹의 거절, 기존 첫 쪽 단일·쌍의 강제 종료 복구를 별도로 검사한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native --no-run
$base = 'window::window_tabs_test::window_table_caption_test'
foreach ($case in @('draft_second_page_text_box_survives_forced_restart',
    'draft_text_box_rejects_ambiguous_second_page_and_non_direct_owners',
    'draft_text_box_roundtrips_only_the_verified_dirty_selection',
    'draft_twin_text_boxes_restore_only_the_verifiable_selected_owner')) {
    & $testExe --exact "${base}::$case" --nocapture --test-threads=1
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

첫 명령은 Cargo 재현용이다. 지정 기준의 `document_menu.rs`는 `UserStyleShortcuts`와 `ReadSelection`에 같은 값 `1637`을 사용해 E0081로 중단된다. 실제 Win32 하니스에는 무시 경로의 복사본에서만 `ReadSelection` 선언과 일치 검사의 숫자를 `1638`로 바꿨다. 이 메뉴 명령은 이번 검사에서 호출하지 않았다. 하니스는 오프라인 Rust 1.93.1 GNU와 준비 엔진 `51a97fdb577378f1`로 직접 빌드했다. 준비 매니페스트의 254개 패치 SHA-256을 검증했다. 기존 복구 스키마를 사용한다. 합성 문서·폐기 프로필과 비표시 Win32 데스크톱에서 시험했다. 세 쪽 이상 문서의 후속 페이지, 한글 2024, 외부 계정과 실제 설치판은 범위 밖이다.

검수 하니스 SHA-256은 `a0b1bf68aa6d827628ed614c7cd2c5495921ea491649ac583102446e833180ef`다. 두 번째 쪽 강제 종료·재시작 25.73초, 모호한 쪽 및 비지원 개체 거절 7.48초, 첫 쪽 단일 복구 16.44초, 첫 쪽 쌍 복구 20.04초였다. 네 테스트 모두 종료 코드 0을 반환했다.

```text
hwp: v3 recovered exact second-page owner, anchor caret, and modal range; original SHA-256 unchanged
hwpx: v3 recovered exact second-page owner, anchor caret, and modal range; original SHA-256 unchanged
Hwp: latest v3 rejected a second page with two rectangles; rotated and grouped owners remained unselected
Hwpx: latest v3 rejected a second page with two rectangles; rotated and grouped owners remained unselected
```
