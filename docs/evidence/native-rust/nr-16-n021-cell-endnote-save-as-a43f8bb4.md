# N021 셀 미주 Alt+V 네이티브 경계

기준 `a43f8bb4b6b47530c4009c20460d639695595f9e`. 기존 Chrome 검수의 HWP/HWPX 셀 미주 선택과 별도 파일 저장은 [레거시 기록](../parallel-implementation-2026-11-22/table-cell-endnote-save-as.json)에 있다. 이 경로의 Win32 이관은 네이티브 입력 위치 계약이 확보될 때까지 대기한다.

- 고정 엔진의 `wasm_api.rs`는 `hit_test_table_cell_endnote`와 `get_table_cell_endnote_caret`를 내보낸다. 실제 `DocumentCore` 조회와 범위 함수는 crate 내부이며, 이 기준의 `rhwp-wrap::Document`에는 해당 조회가 없다.
- Win32 `EngineCellViewResolver::hit`는 `view_cell_hit`에서 일반 셀 문단 위치를 받고, `CellViewLocation`은 일반 셀 캐럿 또는 셀 블록만 표현한다. `BodyNoteAddress`는 최상위 본문 문단과 노트 컨트롤·내부 문단만 가리킨다. `Preview::body_note_for_edit`는 셀 포커스가 있는 경우 거절한다. 셀 소유 경로, 미주 컨트롤, 미주 문단 및 UTF-8 선택 양 끝점·방향을 조합한 네이티브 편집 세션이 없다.
- `MenuCommand::SaveAs` 및 `Ctrl+Shift+S`는 기존 `FileCommand::SaveNew`에 연결되어 있다. 선택 경로는 `DocumentFileSession::save`에서 뷰를 저장하고 새 파일 쓰기 정책을 적용한 뒤 파일 바인딩을 갱신한다. 이 기존 저장 경로는 일반 셀이나 본문 미주 상태를 셀 미주로 해석할 근거를 제공하지 않는다.

재착수에는 HWND의 정확한 hit 결과를 문서·리비전·탭, 셀의 중첩 경로, 미주 컨트롤과 문단, 양방향 UTF-8 선택으로 연결하는 포트가 필요하다. 저장 취소와 새 경로 저장 후 같은 소유자와 캐럿을 복원하고 오래된 결과를 버릴 수 있어야 한다. 그 뒤 해당 문맥에서만 기존 저장 명령을 호출하고 실제 HWND에서 AltGr, TSF, 모달, 그 밖의 메뉴·입력을 대조할 수 있다.

현재 후보는 정적 소스 검수만 포함한다. 기존 키·메뉴·저장 동작은 유지된다. 합성 HWND, 양형식 저장 취소·저장·재열기와 AltGr/TSF/모달 입력은 미실행이며 새 Rust 컴파일이나 링크는 시작하지 않았다. 로컬 정적 검사 로그는 `build/n021-cell-endnote-save-as/source-audit.log`다.
