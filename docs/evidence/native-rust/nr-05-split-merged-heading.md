# NR-05 · NR-12 분할 표의 병합 제목행 선택

기준 main `1248b38f`와 작업 브랜치의 로컬 병합 `41bbf337` 위에서 가로 병합 제목행을 검증한다. 첫 쪽의 원본 병합 제목행은 병합 셀로 선택할 수 있다. 뒷쪽의 복제 제목행은 화면에 표시되며, 클릭과 직접 셀 보기에서 선택 주소로 제공되지 않는다. 셀 보기의 네이티브 명중 결과는 동일 쪽에 완전히 표시된 원본 병합 셀 영역과 일치해야 한다.

`split-merged-heading.hwpx`는 행 단위로 두 쪽에 걸쳐 나뉘는 12행 표다. 상단 두 제목행 가운데 첫 행이 가로로 병합되어 있다. 정수·날짜 메뉴에 사용한 평면 표 경로는 유지한다. 표 전체가 페이지 경계를 넘을 때 이 후보는 병합 제목행을 구조적으로 분할하는 기능까지 확대하지 않는다.

Windows 격리 시험 2건이 통과했다. 새 병합 제목행 시험은 HWP와 HWPX 각각에서 복제 제목행 선택·분할 거절과 버전 보존을 확인했다. 기존 정수·날짜 실제 모달 시험과 메뉴·채우기 표적 회귀 5건도 통과했다. 같은 쪽의 일반 자료 셀에 문자를 입력한 뒤 Undo 한 번으로 원래 저장 바이트를 복원하고 추가 Undo가 없는지 확인한다. Redo 후 실제 파일을 저장해 재열고 병합 제목행, 반복 표시와 본문 셀 변경을 확인한다. 입력 파일 바이트도 비교한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 merged_header_copy_cannot_select_its_source_or_consume_undo native_table_fill_modals_cancel_and_apply_in_both_formats
```

캐시 검사 명령과 로그는 `build/rhwp-wrap/table-spans-cached/VerifySplitMergedHeading.ps1`, `win32_split_merged_heading.log`, `win32_split_merged_heading_desktop.log`다. 픽스처 생성 스크립트와 소스는 같은 경로의 `GenerateSplitMergedHeading.ps1`과 `generate_split_merged_heading.rs`에 있다. 중첩 표와 한글 앱 비교는 별도 범위다.
