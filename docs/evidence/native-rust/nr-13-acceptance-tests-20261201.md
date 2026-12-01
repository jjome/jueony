# NR-13 구역·단·용지·바탕쪽 완료 조건 시험 (2026-12-01)

통합 `7b9ea39ba`를 합친 뒤 A026·A027·A028·A040·A041·A044·A045·A046의 구현(DONE)을 통합 실행이 이름으로 확인할 수 있도록 시험을 더했다. 빌드·시험은 돌리지 않았다. 시험은 모두 편집기 크레이트의 통합 시험 파일 `apps/editor-native/tests/nr13_acceptance.rs` 하나에 있고, 공개 편집기 API(`jueony_editor_native::open`)만 쓰는 비GUI 시험이라 격리 데스크톱이 필요 없다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test nr13_acceptance
```

공통 확인(각 시험이 HWP·HWPX 두 형식에서): 거절한 시도는 바이트와 이력을 바꾸지 않는다, 적용은 한 번의 편집이다, 저장해 다시 열면 같은 값이다, 쪽 수와 이웃 쪽의 글자 배치가 맞다, 다른 구역(또는 같은 구역)에 붙여 넣은 PNG 자산이 같은 바이트로 다시 그려진다, 한 번 되돌리면 원래 바이트, 다시 실행하면 저장 바이트다. 고정 문서 구성은 기존 기능별 시험(`native_section_merge.rs`, `native_remove_empty_section.rs`, `native_page_setup_scope.rs`, `native_page_hide.rs`, `native_master_position.rs`, 래퍼 `columns.rs`·`page_background.rs`)을 따랐다. 기존 시험 이름은 바꾸지 않았다.

| ID | 새 시험 | 이 시험이 더 보는 것 |
|---|---|---|
| A026 | `a026_section_merge_reopens_keeps_the_neighbor_png_and_undoes_in_both_formats` | 첫·없는 구역과 다단 왼쪽 구역 거절, 합친 자리 캐럿, 왼쪽 용지 유지, 3쪽→2쪽, 셋째 구역 PNG 보존 |
| A027 | `a027_empty_section_removal_reopens_keeps_the_previous_png_and_undoes_in_both_formats` | 빈 구역이 아닌 머리·다른 자리·다단 빈 구역 거절, 3쪽→2쪽, 앞뒤 용지 유지, 앞 구역 PNG 보존 |
| A028 | `a028_section_break_reopens_inherits_paper_keeps_the_png_section_and_undoes_in_both_formats` | 그림 구역·문단 머리·글자 경계 아님·없는 문단 거절, 새 구역의 용지·한 단 상속, 2쪽→3쪽, 앞 구역 PNG 보존 |
| A040 | `a040_section_columns_reopen_with_a_visible_second_column_keep_the_png_section_and_undo_in_both_formats` | 0단·1단 간격·폭 초과(쪽 설정 오류)와 그림 구역(미지원)·없는 구역 거절, 둘째 단에 글자가 그려짐, 이웃 구역 한 단·PNG 보존 |
| A041 | `a041_page_hide_flags_reopen_keep_layout_and_undo_in_hwpx_and_refuse_hwp_and_pictured_pages` | HWPX: 첫·없는 쪽, 다른 쪽에 쓴 승인, 다른 쪽에 PNG를 붙인 문서 거절, 여섯 플래그 재열기, 쪽 배치 불변. HWP: 쪽 감추기 거절(설계상 HWPX 재열기 증명이 필요) |
| A044 | `a044_solid_page_background_reopens_paints_only_its_section_keeps_the_png_and_undoes_in_both_formats` | 없는 구역 거절, 같은 색 재적용 무편집, 첫 쪽만 칠해짐, 본문 배치 불변, 지우기 재열기, 같은 구역 PNG 보존 |
| A045 | `a045_master_line_reopens_on_its_section_pages_keeps_the_png_and_undoes_in_both_formats` | 빈 줄·제어 문자·없는 구역 거절, 그 구역 쪽에만 한 줄이 그려짐, 다른 구역 쪽 불변, PNG 보존 |
| A046 | `a046_master_line_deletion_reopens_without_the_line_keeps_the_png_and_undoes_in_both_formats` | 없는 구역 거절, 바탕쪽 없는 구역 지우기 무편집, 여러 줄 바탕쪽 지우기 거절, 쪽에서 줄이 사라짐, 되돌리면 다시 그려짐, PNG 보존 |

제품 쪽 변경은 없다. 완료 조건 중 외부 환경 없이 할 수 있는데 빠진 구현은 찾지 못했다.

남는 것(외부 환경 필요): 한글 2024와의 쪽·단 조판 대조(12-01 결정으로 보류), 실제 Windows 메뉴·승인 창 경로는 기존 격리 Win32 시험이 맡는다.
