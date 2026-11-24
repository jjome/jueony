# G091 동일 텍스트 Rectangle 두 개의 미저장 복구

기준은 `7e4d7172b84880241aa77e557a9b15931da4fb21`이다. 정상 저장본 N014 합성 fixture를 재사용해 첫 쪽의 독립적인 직접 Rectangle 글상자 두 개를 HWP·HWPX로 연다. Win32 창에서 본문을 수정하고 두 글상자에 같은 미저장 값을 입력한다. 소유자가 다른 글상자로 전환하면 이전 모달 범위가 적용되거나 복구 기록에 포함되지 않아야 한다.

새 범위는 현재 선택 소유자의 첫 쪽 렌더 항목이 정확히 하나이며 기존 직접 Rectangle 복원 조건과 텍스트 해시가 일치할 때 적용한다. 한 페이지에 여러 글상자가 있는 미저장 복구에 한해, 디스크에서 검증한 v3 봉투를 요구한다. v3의 기존 해시는 본문 바이트, 선택 소유 주소·범위와 업무 메타데이터를 함께 검사한다. 기록을 읽은 뒤 코드에서 선택을 다시 지정하면 검증 상태를 해제한다. 레거시 v1·v2 해석과 기존 단일 글상자 조건은 유지한다.

테스트 전용 작성 프로세스 두 개를 v3 발행 확인 직후 강제 종료한다. 새 Win32 프로세스의 복구 확인창에서 승인하고 두 번째 글상자의 소유 주소와 P 속성 모달 범위를 비교한다. 원본 파일 SHA-256은 작성과 재시작에서 비교한다. 첫 번째 글상자의 실제 주소로 선택 필드 바이트만 바꾼 합성 복구 레코드는 해시 검증에 실패해야 한다. 같은 표시 이름의 다른 업무 초안은 본문을 열 수 있지만 원 업무의 선택을 가져오지 않아야 한다. 두 번째 글상자의 텍스트와 주소를 유지하고 회전만 적용한 별도 레코드도 선택 복원을 거절해야 한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --no-run
& $windowTests --exact window::window_tabs_test::window_table_caption_test::draft_twin_text_boxes_restore_only_the_verifiable_selected_owner --nocapture --test-threads=1
& $windowTests --exact window::window_tabs_test::window_table_caption_test::draft_text_box_roundtrips_only_the_verified_dirty_selection --nocapture --test-threads=1
& $windowTests --exact window::window_tabs_test::window_table_caption_test::twin_textbox_selection_restores_only_for_the_selected_owner --nocapture --test-threads=1
& $windowTests --exact window::recovery_process_test::forced_editor_exit_restores_both_native_formats --ignored --nocapture --test-threads=1
& $libraryTests --exact recovery_store::tests::legacy_schemas_open_and_retry_beside_integrity_schema_in_both_formats --nocapture --test-threads=1
& $libraryTests --exact recovery_store::tests::integrity_schema_covers_every_field_and_isolates_damage_in_both_formats --nocapture --test-threads=1
```

첫 명령은 Cargo 재현용이다. 실제 하니스는 오프라인 캐시의 Rust 1.93.1 GNU 도구와 고정 엔진 `51a97fdb577378f1`을 사용해 직접 빌드했다. 준비 매니페스트의 패치 SHA-256 254개를 체크아웃과 대조했다. 임시 프로필과 비표시 Win32 데스크톱만 사용했다. 봉투 해시는 전자서명이나 로컬 파일 접근 제어를 제공하지 않는다.

여섯 표적 테스트가 각각 1건 통과했다. 두 글상자 강제 종료·재시작 22.10초, 단일 글상자 복구 23.18초, N014 정상 저장본 8.36초, 일반 본문 강제 종료·복구·별도 저장 44.92초, 레거시 1·2 읽기 0.50초, v3 무결성 0.80초였다. Win32 하니스 SHA-256은 `fa44d3824c9410d21d31aa1f15f974cce7f59dd0c0c257c09557e2f9a9b7052d`, 라이브러리 하니스 SHA-256은 `bad2760190fb09171f13897835078d4735cfce3903b0e9d1a5d8c9a341aa8580`이다.

```text
hwp: second matching Rectangle recovered from verified v3; swapped owner bytes, foreign same name, unverified capture, and rotation rejected
hwpx: second matching Rectangle recovered from verified v3; swapped owner bytes, foreign same name, unverified capture, and rotation rejected
```

검증은 첫 쪽의 비회전 직접 Rectangle과 그 안의 단일 평문 문단으로 한정한다. 다음 쪽과 그룹·셀 안 글상자, 정규 설치본은 이 검수 범위 밖이다.
