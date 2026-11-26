# NR-16 G018 메뉴·Agent 거절 판정 대조

기준은 `348e5884ee31e4d9ec4dbe30427273b6c54132e1`이다. 메뉴의 표 변환과 다른 형식 저장, Agent의 승인 뒤 본문 적용을 소스로 대조했다. 이 범위에서 제품 가드의 거절을 성공으로 표시하는 경로를 확인하지 못했다.

| 제품 경계 | 기준 소스에서 확인한 분기 | 합성 검수 표적 |
| --- | --- | --- |
| 탭 구분 본문을 표로 변환 | `WM_COMMAND` → `run_table_span_command` → `Preview::convert_tabular_text`. 보호된 문단, 일부 문단 선택, 열 수 불일치는 실패 안내로 돌아간다. 성공 안내는 편집 성공 분기에 있다. | `window::window_table_conversion_test::native_tabular_text_conversion_roundtrips_both_formats`. HWP/HWPX의 구체적 실패 안내, 원본 바이트, 같은 리비전, Undo 뒤 같은 리비전을 확인한다. |
| 다른 형식으로 저장 | `MenuCommand::SaveAs`는 `FileCommand::SaveNew`를 사용한다. `FileError::Document(ContentLoss)`는 손실 방지 안내로 연결된다. | `loss_notice_explains_the_rejection_and_same_format_save_as_works`의 실제 모달 경로와 `reserved_textbox_alignment_save_as_refuses_loss_without_creating_a_copy`의 출력 부재·원본 바이트 단언을 사용한다. |
| Agent 승인 지연 적용 | `apply_document_review`는 편집 오류를 `ReviewApplication::Notice`로 돌려보내며 Git 기록은 `Ok(true)` 분기에서 시도한다. `apply_queued_agent_review`는 `Notice`를 실패 활동 및 오류 안내로, 실제 변경을 적용 활동으로 전달한다. | `window::window_model_agent_test::window_agent_receipt_test::native_agent_receipt_history_and_save`의 양형식 승인 뒤 파일 잠금은 정확한 오류, 같은 리비전, Undo/Redo, 원본 바이트를 확인한다. `preview::tests::approved_agent_body_review_publishes_one_workspace_event`의 양형식 승인 뒤 업무 파일 보호는 Git 이력 개수가 유지되는지 확인한다. |

통합 시험에서는 같은 합성 업무 안에서 원본 바이트와 리비전, Undo/Redo 상태, 문서 영구 ID의 Git 버전 목록을 명령 전후에 대조한다. 이력 목록은 개수에 더해 이벤트 ID와 원본 blob ID를 비교한다. 성공한 실제 편집을 양성 대조로 둬 이력 검사가 해당 문서에 연결됐는지 확인한다. 기존 표적의 단언은 표의 범위까지이며, 세 경로를 한 업무에서 검증하는 절차는 미실행이다.

45차 링크 슬롯 중에는 소스와 기존 표적만 확인했다. Cargo, 신규 링크, 합성 HWND 실행은 시작하지 않았다. 이 기준에서의 런타임 결과와 Git 목록 동등성은 통합 슬롯에서 검증해야 한다.
