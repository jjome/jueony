# NR-17 N001 / G097 복합 겹침 저장 경계

기준 d2f38ccd2c1093756d23ed0f7972d5c8965728cf. 체크리스트 N001·G097과 138-n001-storage-current-closure.md의 검수를 대조했다. 이전 N001 근거는 다단 및 복합 표, 앞 문단 재조판, 두께·여백으로 달라지는 현재 조판을 정상 시료에 한해 저장하고, 공개 배치 또는 소유 증명이 실패하거나 한도를 넘으면 원본을 유지하며 거절하는 범위다. 실제 사용 다단 8조합·48회와 안 여백 4→6mm 저장, 과대 3단 HWPX 4건 거절은 기존 근거다. 현재 회차에는 이를 새로 실행하지 않았다. 캡션 양수 오프셋 네 방향의 공식 257 근거는 nr-17-g106-left-caption-8af12466.md와 nr-17-g106-batch35-positive-cb5382618.md에, 잠금·동일 바이트 교체 및 기존 대상 거절의 실제 HWND는 nr-17-g097-batch31-hwnd-0a2421af8.md에 있다.

현재 시험 소스 apps/editor-native/tests/native_multipage_storage.rs를 Windows GNU Rust 1.93.1로 소형 직접 링크했다. 257 준비 매니페스트 SHA256 D6DAC3BAA7E2B64CE44CFECB2E7D0C1F2A60C1C8BC2BB89E804EA3A44D2B9293, 읽기 전용 앱 RLIB SHA256 42370EC3A16593187263D61FC404AEC12E871E23024C9B68B38BEEDFD25238AA, 시험 EXE SHA256 B1C46F67ED22329DB9CE30C190D75B3788549C5FF5FADF9765811E717D46728B. 공유 캐시의 사용 전후 SHA256은 같았다. 최신 앱 전체를 다시 컴파일하지 않았다.

build/n001-g097-257/run.ps1이 다음 표적을 각각 --exact --nocapture --test-threads=1로 실행했다. 모두 종료 0, 합계 7건 통과. 원시 표적별 로그와 RLIB 목록은 같은 폴더에 있다.

- page_crossing_overlaps_preserve_frame_ownership_in_both_formats 및 intersecting_hwp_bound_save_and_save_as_keep_page_owners. 양형식 프레임·소유 재열기와 실제 프레임이 교차하는 HWP의 일반 저장·다른 이름 저장을 확인했다.
- row_split_preserves_fragment_origin_and_following_body_in_both_formats 및 nested_table_layout_survives_disk_and_recovery_in_both_formats. 분할 조각 원점, 후속 본문, 중첩 소유와 배치가 저장·복구 후 유지됐다.
- g071_hwp_following_table_keeps_occupied_flow_after_native_cell_edit. 첫 표 셀을 편집한 뒤 후속 표가 차지하는 흐름을 보존했다.
- page_crossing_overlap_with_metadata_loss_keeps_the_source_and_existing_target 및 nested_table_conversion_loss_keeps_source_binding_and_target_bytes. 손실 예상 변환이나 기존 대상 저장을 거절하고 원본·기존 대상·파일 연결을 보존했다.

확인한 정규 범위에서 새 손실을 재현하지 않아 제품 또는 패치 후보를 만들지 않았다. 공식 앱의 동일 기준 GUI, 독립 한글 합본 비교, 그리고 과거 좌표 손상의 별도 반례는 이번에 미실행이다.

## 앱 RLIB 출처와 적용 범위

7개 표적의 RLIB는 공식 Windows GNU 릴리스 소스 ddb5a56d854960d176468829fe27c47400446c78에서 생성됐다. c923 작업트리의 build/nr25/release-ddb5a56d/build.ps1은 해당 소스의 제품 입력을 git diff로 확인한 뒤 --release --locked --offline --jobs 1로 build/nr25/release-4bde1a73/target에 빌드한다. release.log에 rhwp-wrap과 jueony-editor-native 컴파일이 기록돼 있다. RLIB의 수정 시각은 2026-11-27 04:14:21 KST이며 04:16:34 발행된 영수증보다 앞선다. 현재 캐시 RLIB SHA256 42370EC3A16593187263D61FC404AEC12E871E23024C9B68B38BEEDFD25238AA가 실행 기록과 일치한다. receipt.json SHA256 B6B37E724062DE698376ED9D4AA415073BAB59D81C7C6556780AB380EAE19DCE, build.ps1 SHA256 2178CE9FE34CF2602C1717611F40C9FBA7466FFFA686DAFD70C5F299AB1DC0C4. 영수증은 고정 소스를 증명하며 RLIB 지문은 시험 기록과 현 캐시의 별도 대조다.

ddb5a56d는 d2f38ccd2의 조상이다. 비교 결과 257 패치 체인·앱 Cargo.lock·native_multipage_storage.rs·복구 스냅샷/저장소가 동일하다. 일반 Save/Save As 함수는 주석 추가만 있으며, 일반 파일 저장 어댑터와 기존 HWND 일반 저장 분기는 유지됐다. 파일 어댑터·창·래퍼에는 인증된 별도 암호 사본 편집/저장 경로가 추가됐고 Host는 작업공간 편집 정책 결속을 현재 리비전으로 제한한다. 래퍼의 나머지 변경은 셀 분할·머리말·문단 정렬이며 시험의 비보호 겹침 파일 인코딩/재열기와 기존 단순 셀 편집에 해당하지 않는다. 7건은 ddb5a56d RLIB에서 실제 실행됐으며, 두 기준에 공통인 비보호 파일 API의 저장/복구·겹침 배치에만 적용한다. d2f38ccd2의 보호 사본·리비전 결속 또는 최신 Win32 배치는 이 실행으로 판정하지 않는다.

## 구현 완료 권고

- N001. 138 문서와 CSV의 구현 계약에 맞춰, 증명 가능한 다단·병합·분할·캡션·편집 후 재조판의 현재 저장 경로와 증명 불가 시 안전 거절을 구현 완료로 유지할 수 있다. 전체 검증은 부분 상태를 유지한다. 138이 남긴 최종 독립 한글 합본 비교와 정상 설치본에서의 같은 범위 실행은 각각 후속 검증이다.
- G097. 확인된 공개 배치·소유 및 원본 보호 계약은 구현 완료를 유지할 수 있다. 변환 손실·기존 대상·미생성은 이번 파일 포트, 잠금·동일 바이트 교체·실제 Undo/Redo는 31차 격리 HWND의 별도 증거다. 과거 좌표 손상 원형의 최신 재현은 해당 시료가 확보될 때의 별도 회귀 검증으로 표시한다. 공개 보존 계약 바깥의 원시 미관측 레코드와 독립 한글 출력 동일성은 미확인이다.
