# NR-12 G121 날짜 채우기 거절과 원본 보존

기준은 main `9d255e6e`다. 기존 입력 계약인 `YYYY-MM-DD`와 달력·범위 검사, 대상 셀의 래퍼 트랜잭션을 재사용한다. 채우기 승인에는 해당 문서 버전·셀 블록·쪽과 미리보기를 만든 편집기의 식별자를 함께 묶는다. 문서 번호와 리비전이 우연히 같은 다른 탭은 독립 편집기이므로 기존 승인을 사용할 수 없다. 같은 보호가 공용 정수 채우기 승인 경로에도 적용된다.

실제 격리 Win32에서 HWP·HWPX 파일 각각에 다음 사례를 적용한다.

- 셀 사이 일반 마우스 드래그 후 날짜 메뉴가 비활성 상태인지 확인한다. F5 블록을 선택한 뒤 존재하지 않는 윤일 `2023-02-29`, 자릿수가 어긋난 `2024-2-09`, 첫 대상은 유효하지만 두 번째 월 대상이 범위를 넘는 `9999-11-30`을 메뉴에서 거절한다. 확인 모달과 새 Undo가 생기지 않는다.
- 첫 문서의 잘못된 값을 `2024-01-31`로 수정하고 같은 메뉴에서 월별 채우기를 다시 실행한다. 새 편집 한 번으로 `2024-03-31`이 생기고 Undo 한 번으로 사라진다.
- 승인 대화상자가 열린 뒤 리비전과 범위가 같은 다른 탭으로 바꾸거나, 같은 탭에서 별도 셀을 편집·Undo하고 원래 범위를 다시 선택한다. 기존 승인을 눌러도 채우기가 기록되지 않는다. 다른 탭은 자체 미리보기를 여전히 만들 수 있고, 같은 탭의 기존 Redo는 보존된다.
- 별도 저장·재열기에서 시작값, 두 대상 셀과 이웃 셀이 유지되며 입력 파일 바이트가 보존된다. 기존 월말 성공·취소 및 정수 채우기 양형식 시험도 함께 실행한다.

```powershell
cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 native_date_fill_rejections_preserve_files_and_table_history_in_both_formats native_table_fill_modals_cancel_and_apply_in_both_formats date_fill_menu_flow integer_fill_menu_flow
cargo test --release --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --test table_dates
```

준비 Windows GNU 캐시와 격리 프로필로 실행했다. 앱 표적 6건과 래퍼 3건이 통과했다. 로그는 `build/rhwp-wrap/g121/win32-final.log`와 `wrapper.log`다. 이번 후보에서 전체 Cargo와 독립 한컴 한글 비교는 실행하지 않았다.
