# NR-26 43차 Windows 검수 준비

기준 `d21aa826d`에서 G038 `871145b49 8a75edb5e`, N016 `c39cf27df`, G113 HWP 래퍼 증명 `f9eac60b4`를 순서대로 충돌 없이 적용했다. 준비 소스 `6447fa2a05438f39796629ad2cce20792f4a6682`, 트리 `ba46aa84dd5befa193c49af1b61d45e6eb8e9b07`, 아카이브 SHA-256 `eebe5bc82d37d93dfbba928281880bc2339677a3dfde54b50597f0831eb73e5d`. 메뉴 선언이 42차와 동일하다. 42차 성공·미등록 기록과 안정 G038 입력 8개를 포함한 2645개 경로를 `build/nr26/batch43-preparation/preserved-before.json`에 기록했다.

안정 경로 `C:/Users/jjome/Documents/work/projects/jueony/jueony/build/nr26/preserved-g038`의 미주 HWP SHA-256은 `9aae83bb7360aa922ed189a6c7008ac9050625ad819554d7c7d87cb88db19ac8`, HWPX는 `21870578cf4796eae6cb361cfe7308dc8afa84f9eb9d036e5646112468405479`다. 원본과 새 읽기 전용 사본이 일치했다. 나머지 안정 머리말·각주·꼬리말 6개도 이전 읽기 전용 사본과 동일했다. 5da2d0b6 공식 ZIP과 영수증은 이 준비 확인 시 생성 전이었다. 출시팀의 완료 콜 뒤 읽기 전용으로 지문을 점검한다.

- 앱 등록 후보 11건. `g038_native_direct_endnote_style_order_{hwp,hwpx}`, 기존 머리말·각주·꼬리말 양형식, `native_root_cell_input_field_read_dialog_preserves_owner_and_direction`, `native_root_cell_input_field_view_reopens_in_both_formats`, G113 기존 HWPX 메뉴 대조.
- 공식 257 래퍼 등록 후보 6건. `g038_direct_endnote_style_order_{hwp,hwpx}`, `overlapping_root_table_cells_do_not_offer_a_field_selection`, `nested_caret_resolves_utf8_boundaries_in_both_formats`, `g113_hwp_single_slot_doc_info_regeneration_requires_exact_raw_delta`, `g113_hwp_doc_info_oracle_preserves_opaque_records_and_language_order`. HWP 신규 글꼴의 사용자 메뉴 연결은 해당하지 않는다.

실행기 구문 검사와 `git diff --check`를 통과했다. 실제 `--list` 등록명은 승인된 링크 후 확인한다. 타입·링크·런타임은 #16 슬롯 종료 및 실행 콜 전까지 미실행이다.
