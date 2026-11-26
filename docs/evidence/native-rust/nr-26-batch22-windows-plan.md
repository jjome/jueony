# NR-26 22차 Windows 통합 검수 준비

로컬 main dd7c6c56fadb9887c8839f173761168bde56e82b에 R01 3e43ba9ce와 인수인계 881c43dd0을 순서대로 충돌 없이 적용했다. 고정 후보 6f78e1f52a093e201f70dead2ccb6394ec65e238, 트리 d943c96685337a430709b820b6986cf93530f755. git diff --check 통과. #08 Windows OS 33 비교 fixture와 #05 머리말 1852 연결 후보는 결정 대기다.

별도 검수 입력은 build/nr26/batch22/product에 전개했다. 공식 rhwp 257패치 ccf528d99a449241, upstream 1a76570e833917d15817415a53c09ad61ab3203f, 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 대조했다. 21차와 엔진 패치·준비 스크립트·앱 Cargo.lock이 같다. MenuCommand ID 294개 중복 0. 1852는 ParagraphStyleAlignment이고, 인수인계 1732는 메뉴가 아닌 소유 비교 창의 버튼 ID다.

21차 확대 검수 후 보존 영수증 123개를 다시 확인했다. 21차 본 검수·확대 비GUI의 원본 아카이브, 두 EXE, 프로필·명령·stdout·stderr·재시도와 종료 기록, 시료를 더한 새 영수증은 207개 항목이다. 기존 이력 비교 OS 33 실패 로그를 포함한다.

| 파일 | SHA-256 |
| --- | --- |
| product.tar | 545799b1155d581d5397f0cc4083da421fc15812f662ff6a9124b811d54b2dd9 |
| preserved-before.json | 68c5c56f3ab4094769cd3adccfa4207a446820327de9b84154dc36ee5eda611d |
| menu-check.log | 3b6b798832ff25fb11b2a523a3382d052c06ffaaf83e62f676491a0db0a663f7 |
| filter-source.log | 58d5c11d0fb4f9f68c50fd5ed640beffae29843cad8c2ae7ca9bce8984352450 |
| run-core.ps1 | 3a01b6e5b5609d0a1457880a0131b45193872243d7e4c3ad27baf6f432950871 |
| run-hwnd.ps1 | 64587ebf21a0953c7c870846b73775106dcf23377647ff8a2e055e230e23f8c6 |
| run-history-lib.ps1 | 86e02e81a2b71ed083e3652342443b6b35050be3e036cd4c73402443308dc14d |
| run-r01-probe.ps1 | 2df2ecad2ef25a11c7fa330d21af6debe4ff30bfeb73fa92f762b018f76946c8 |
| R01 휴대형 소비자 소스 | ac7e42d497419e226bb2ed2b9abf8e4d8475125d3bb4b62dc91a7aae2ea7dd5f |

| 범위 | 예상 표적 |
| --- | --- |
| 이력 복원과 늦은 보호 | history_picker_restores_both_formats_and_rechecks_late_protection |
| 기존 비교 위치 이동 | workspace_history_comparison_jumps_without_editing_or_consuming_undo |
| 이름 붙은 결재 제출본의 2행 2열 | approval_submission_history_jumps_to_exact_budget_cell_in_both_formats |
| 두 과거 버전 | history_pane_compares_two_saved_versions_in_both_formats |
| N032·N021 회귀 | n032_regular_menu_reads_and_replans_without_document_edits, n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats |
| document_history 라이브러리 | native_workspace_history, compares_two_git_versions_in_both_formats_without_editing_live_documents_or_history |
| R01 공개 저장 | r01-save-ownership-probe.rs, 후보 빌드 영수증의 앱 rlib로 별도 HWP·HWPX 합성 소비자 실행 |

기존 일관 257 Cargo 캐시에서 Windows GNU release cargo check --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native와 격리 구성 --tests --features native-isolated-desktop-tests,model-loopback-tests를 준비했다. 모든 실행기 PowerShell 구문 검사를 통과했다. #14 독립 HWND와 다음 후보 결정을 확인한 뒤 실제 실행한다. 타입·컴파일·링크·--list·HWND·라이브러리·R01 소비자 실행은 이 준비 시점에 미실행이다.
