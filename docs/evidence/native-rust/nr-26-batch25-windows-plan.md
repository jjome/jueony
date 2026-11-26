# NR-26 25차 Windows 통합 검수 준비

로컬 main cbe35094b786123f492927a50d2529319838669d에서 a6e66f806, d4732bc3c891208828f307273793610366460340, bd7c75c9536b590ae7c4c8d252f4198db9d2b973을 뜻한 순서로 적용해 준비 후보 7f96a5cb1836bcd01600da55bde0a93082f4f940를 만들었다. 이어 e59ccfa3c49013f4fcc242abcc3f57bee01bea9c를 적용했다. 충돌 없이 고정한 최종 후보 1b9d10047ef59ef0aeb6cebe4561a55821344812, 트리 ec35c9272138559575ecbd9c9379605ca6e8ddfa. git diff --check 통과. 마지막 변경은 승인·다이제스트·레이아웃 시험을 전역 ID에 맞추며 제품 코드와 실제 승인 경계를 유지한다.

최종 소스 전개 절대 경로 C:/Users/jjome/.codex/worktrees/jueony-nr26-g019-n022/jueony/build/nr26/batch25-final/product. 공식 257패치 ccf528d99a449241, 고정 upstream 1a76570e833917d15817415a53c09ad61ab3203f, 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 대조했다. 패치·공식 준비 스크립트·Cargo.lock은 24차와 동일하다. 메뉴 ID 294개 중복 0. 1852는 ParagraphStyleAlignment다.

24차의 이전 영수증 378개, 24차 아카이브·두 EXE·실패/성공 원시 로그·네 시료를 합쳐 449개를 준비본에 기록했다. 최종본은 준비본 기록과 네 복사 시료를 더한 458개를 대조한다. 최종 사용 시료 네 개도 기존 알려진 SHA-256과 일치하고 읽기 전용이다.

| build/nr26/batch25-final 입력 | SHA-256 |
| --- | --- |
| product.tar | 4863686648f6da9a5f1f3ab50e7808b907004cdbbce1dc11beb61d173da279cd |
| preserved-before.json | 496b5606f3507b66f51c3d28146596259b1306470d7d25782d0741cc060d897e |
| fixture-before.json | 3c2f8e2eb535a702e92c9e0181e591082faf4656cb2a08eb8ea44c0498ed57e2 |
| filter-source.log | 553c978db0fbeb85a0da0e9c50d29e01504e9559975fc65ccaa11dda8035080d |
| run-core.ps1 | 10b6d2fa50ae6b19b48c6f9c2e72d254c0a1493de4b1e97d3a32635fcdd98c8d |
| run-hwnd.ps1 | 8f20b0dbd96c636ecce723682406f43d5facf331745e4d71ecd4d0b5ffc75ba0 |
| run-macro-lib.ps1 | 59fbf97a86ba295e3bd6b0d3c4127b6559049d640c2b6c2261b1f3358eeeb872 |
| run-agent-review-module.ps1 | a54616e89cba7677cd8b441fbd36f8f66e3f98c23ae9432f7ffc4618cc1790e2 |

| 범위 | 소스에서 확인한 예상 표적 |
| --- | --- |
| N023와 보기 소유 | n023_narrow_dpi_releases_hidden_chat_splitter_capture, native_chat_pane_width_keyboard_mouse_and_restart, g111_tab_close_does_not_publish_zoom_after_a_workspace_switch |
| N031 두 관찰과 업무 왕복 | n031_combined_body_and_layout_requires_exact_dual_approval |
| N018 저장 재시작 | saved_history_restart_starts_empty_in_both_formats |
| 같은 앱 EXE의 23차 실패 대조 | n018_old_approval_cannot_apply_to_reopened_or_restored_document, batch_cancel_scope_revision_and_editor_guards_then_one_undo, changed_active_document_revision_and_paragraph_digest_all_reject, g125_agent_current_page_lookup_does_not_edit |
| 별도 라이브러리 | nr23_section_setup_approval_and_form_replay_in_both_formats, nr23_cell_recording_replays_reviewed_copies_and_preserves_old_schemas |
| 합성 비발송 모듈 | agent_review::tests::, 같은 앱 시험 EXE의 실제 목록과 원래 ignored 유지 |

준비 실행기는 Windows GNU release 일반·격리 cargo check --locked --offline --jobs 1, 일관 257 저메모리 단일 링크, --list로 확정한 exact 폐기 프로세스를 사용한다. 모듈과 라이브러리 집계는 정확 표적과 구분한다. PowerShell 구문 통과. #16 7942101f 릴리스 종료 및 슬롯 확인까지 타입·링크·실제 등록·표적 실행은 미실행이다.
