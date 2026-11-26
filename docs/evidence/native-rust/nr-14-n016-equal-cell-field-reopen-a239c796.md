# NR-14 / N016 같은 값의 표 셀 누름틀 역선택

기준 `a239c796ead2779793f9af41c68e4dbcae9ce6e1`. 합성 1×2 표의 양쪽 셀에 동일한 `가😀나`와 동일 바이트 범위의 단일 누름틀을 넣고 HWP와 HWPX로 저장한다. 기존 별도 프로세스 시험의 임시 업무·문서 보기 저장소에 오른쪽 셀의 역선택 `(7, 0)`을 기록한다.

새 프로세스에서 같은 파일과 업무로 열면 선택 방향이 유지된다. 같은 텍스트와 바이트 범위를 가진 왼쪽 셀, 다른 업무·파일, 다른 파일 지문에는 복원되지 않는다. 보조 평면 문자 내부 바이트는 캡처에서 거절된다. 원본 바이트와 Undo 비생성을 대조했다. 이 사례에서 오복원을 재현하지 못해 제품 경로는 변경하지 않았다. 엔진의 루트 셀 조회는 빈 값과 다중 필드 범위를 거절한다. 이 시험에서 빈 값과 겹친 범위를 새로 저장·재열기 하지는 않았다.

Windows GNU Rust 1.93.1로 `apps/editor-native/tests/native_cell_input_field_read.rs`만 링크했다. `build/n016-field-selection/verify.ps1`은 기존 Windows release RLIB를 읽고, 결과를 전용 작업트리에 기록한다. 준비 엔진은 256패치 `2d33cc40da36477e`, 준비 매니페스트 SHA256 `F7B313C66EC97EF58B208DBF281AF11678A204301C2455F8D123234D16AE3539`이다. 캐시의 앱 RLIB SHA256은 `A20D8F1494D40901DE188F2B0EA8E5473FE97F018D9B6E37A97B2F97FE1D1AA8`. 릴리스 영수증 `3d9665aef` 대비 기준의 필드·보기 저장소·래퍼·Cargo.lock은 동일하지만 전체 제품 소스는 다르므로 정확한 기준의 GUI 실행으로 계산하지 않는다.

`native_cell_input_field_read.exe --nocapture --test-threads=1` 종료 0, 3개 통과. 정확한 자식 프로세스 필터는 `root_cell_input_field_keeps_block_view_boundary_across_processes`. 바이너리 SHA256 `82B7CEDFE6D30B0C96B450DE7110CFD6261426164582281EB6634AA554629367`. 원시 로그는 `build/n016-field-selection/build-retry.log`와 `build/n016-field-selection/test.log`. 실제 HWND, 사용자 프로필 및 외부 서비스는 사용하지 않았다.
