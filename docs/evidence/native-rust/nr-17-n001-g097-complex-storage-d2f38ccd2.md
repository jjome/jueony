# NR-17 N001 / G097 복합 겹침 저장 경계

기준 d2f38ccd2c1093756d23ed0f7972d5c8965728cf. 체크리스트 N001·G097과 138-n001-storage-current-closure.md의 검수를 대조했다. 이전 N001 근거는 다단 및 복합 표, 앞 문단 재조판, 두께·여백으로 달라지는 현재 조판을 정상 시료에 한해 저장하고, 공개 배치 또는 소유 증명이 실패하거나 한도를 넘으면 원본을 유지하며 거절하는 범위다. 실제 사용 다단 8조합·48회와 안 여백 4→6mm 저장, 과대 3단 HWPX 4건 거절은 기존 근거다. 현재 회차에는 이를 새로 실행하지 않았다. 캡션 양수 오프셋 네 방향의 공식 257 근거는 nr-17-g106-left-caption-8af12466.md와 nr-17-g106-batch35-positive-cb5382618.md에, 잠금·동일 바이트 교체 및 기존 대상 거절의 실제 HWND는 nr-17-g097-batch31-hwnd-0a2421af8.md에 있다.

현재 시험 소스 apps/editor-native/tests/native_multipage_storage.rs를 Windows GNU Rust 1.93.1로 소형 직접 링크했다. 257 준비 매니페스트 SHA256 D6DAC3BAA7E2B64CE44CFECB2E7D0C1F2A60C1C8BC2BB89E804EA3A44D2B9293, 읽기 전용 앱 RLIB SHA256 42370EC3A16593187263D61FC404AEC12E871E23024C9B68B38BEEDFD25238AA, 시험 EXE SHA256 B1C46F67ED22329DB9CE30C190D75B3788549C5FF5FADF9765811E717D46728B. 공유 캐시의 사용 전후 SHA256은 같았다. 최신 앱 전체를 다시 컴파일하지 않았다.

build/n001-g097-257/run.ps1이 다음 표적을 각각 --exact --nocapture --test-threads=1로 실행했다. 모두 종료 0, 합계 7건 통과. 원시 표적별 로그와 RLIB 목록은 같은 폴더에 있다.

- page_crossing_overlaps_preserve_frame_ownership_in_both_formats 및 intersecting_hwp_bound_save_and_save_as_keep_page_owners. 양형식 프레임·소유 재열기와 실제 프레임이 교차하는 HWP의 일반 저장·다른 이름 저장을 확인했다.
- row_split_preserves_fragment_origin_and_following_body_in_both_formats 및 nested_table_layout_survives_disk_and_recovery_in_both_formats. 분할 조각 원점, 후속 본문, 중첩 소유와 배치가 저장·복구 후 유지됐다.
- g071_hwp_following_table_keeps_occupied_flow_after_native_cell_edit. 첫 표 셀을 편집한 뒤 후속 표가 차지하는 흐름을 보존했다.
- page_crossing_overlap_with_metadata_loss_keeps_the_source_and_existing_target 및 nested_table_conversion_loss_keeps_source_binding_and_target_bytes. 손실 예상 변환이나 기존 대상 저장을 거절하고 원본·기존 대상·파일 연결을 보존했다.

확인한 정규 범위에서 새 손실을 재현하지 않아 제품 또는 패치 후보를 만들지 않았다. 공식 앱의 동일 기준 GUI, 독립 한글 합본 비교, 그리고 과거 좌표 손상의 별도 반례는 이번에 미실행이다.
