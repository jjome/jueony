# NR-12 G132 중첩 표 가로 병합·분할

main `b3d0c0a6` 기준이다. 본문 표 셀 바로 안의 중첩 표에서 F5와 좌우 방향키로 같은 행의 연속 범위를 선택하고 기존 **셀 병합** 메뉴를 실행한다. 병합 셀은 화면의 원본 프레임에서 단일 블록으로 선택돼 **셀 나누기** 메뉴를 사용할 수 있다. 깊이 1의 기존 셀 경로, 문서 버전, 기존 래퍼 트랜잭션을 사용한다. 쪽에 다시 그린 제목행과 범위가 두 행에 걸친 선택은 편집 대상으로 취급하지 않는다.

래퍼의 모델 검사와 변경 후 표·구역·리소스 지문 검사를 재사용한다. 계산식·필드·복합 셀, 세로 병합, 깊이 2 이상, 너비 증거 또는 엔진의 셀 서식 계약을 충족하지 못하는 격자의 변경은 이 범위 밖이다. 구조 분할 뒤 병합 이전의 내용이 오른쪽 셀로 자동 분배되지 않는다. 왼쪽 셀에 원래 문단이 순서대로 남고 다른 셀은 원래 너비의 빈 셀로 복원된다. 중첩 셀의 단어 편집 및 Agent는 별도 경로다.

합성 픽스처 `g132-nested-span.hwpx`는 폭이 다른 두 열, 굵은 텍스트, 너비 증거 역할을 하는 두 번째 행, 바깥 셀 및 별도 이웃 표를 가진다. 실제 Win32 메뉴 시험은 두 형식에서 병합과 분할을 각각 한 리비전으로 기록하고 단일 Undo/Redo, 여러 행 선택 거절, 원본 바이트, 저장·재열기 후 글자 모양, 너비, 내용과 이웃을 검사한다.

```powershell
cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 nested_horizontal_span_menus_round_trip_both_formats native_table_span_menus_edit_one_history_step_and_reopen_both_formats nested_header_copy_rejects_focus_and_blocks_unsupported_formula_fill native_nested_caret_and_f5_block_restore_in_both_formats
cargo test --release --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --test table_nested
```

준비 Windows GNU 캐시로 빌드한 격리 Win32 시험 4건과 기존 중첩 표 래퍼 시험 1건이 통과했다. 로그는 `build/rhwp-wrap/g132/win32-final.log`, `wrapper-final.log`다. 준비 엔진 `51a97fdb577378f1`의 패치 해시 254개가 기준과 일치했다. 시험 프로필은 같은 경로의 `profile`이다. 전체 Cargo와 독립 한컴 한글 비교는 수행하지 않았다.
