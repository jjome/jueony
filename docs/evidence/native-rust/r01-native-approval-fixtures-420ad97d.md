# R01 · 전역 문서 ID와 기존 승인 시험

기준 420ad97d0. 23차 격리 실행기 SHA-256 f3f7be4320b15defa66784b62c2f1fd7627f4c82e18d85ef1e8ef5c48ab49a98을 영수증과 대조했다. 시험별 폐기 TEMP/TMP/APPDATA/LOCALAPPDATA에서 다음 네 필터를 각각 단독 실행했다. 모두 종료 101, 같은 개정 0에서 서로 다른 문서 ID를 전체 버전 동일성으로 비교한 단언만 먼저 실패했다.

- agent_review::tests::n018_old_approval_cannot_apply_to_reopened_or_restored_document
- agent_review::tests::batch_cancel_scope_revision_and_editor_guards_then_one_undo
- agent_review::tests::changed_active_document_revision_and_paragraph_digest_all_reject
- preview::agent_layout_audit::tests::g125_agent_current_page_lookup_does_not_edit

검색으로 확인한 추가 라이브러리 표적

- macro_replay::section_tests::nr23_section_setup_approval_and_form_replay_in_both_formats
- macro_store::tests::nr23_cell_recording_replays_reviewed_copies_and_preserves_old_schemas

수정은 시험 네 파일에 한정한다. 외부 편집기·재열기·복원 문서는 ID 불일치 및 개정 번호 일치를 검사한다. 문단 다이제스트는 컨텍스트 검사에서 ChangedContext를 직접 확인하고, 동일 승인 적용 호출은 소유권 우선 StaleDocument를 확인한다. 이전 승인·범위·리비전 거절과 정상 적용/Undo 단언을 유지한다. 제품 변경은 없다.

원시 재현 로그는 build/r01-approval-fixtures의 시험명 로그 3개와 g125.log다. 위 여섯 표적의 수정본 실행은 다음 고정 시험 바이너리의 대조 범위다. 이번 차수에 새 GUI나 전체 테스트 실행 파일을 링크하지 않았다.
257패치 작업자 캐시를 읽기 전용으로 연결한 Windows GNU 라이브러리 시험·격리 창 시험 메타데이터 타입 검사 종료 0. build/r01-approval-fixtures/type.ps1, type.log SHA-256 b45da6324332ce23f7a34c99bd2f696933e54e123527baeb651bc77891e824a6.
