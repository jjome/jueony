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

## 22차 완성 후보 실제 결과

준비 후보에 8ac97dadeec8ca6e8e9a5c77d320dcf9306747a8 및 30c4be2f99f2cd7a08e150372fe78c1b2259ee02를 순서대로 적용했다. 고정 e68099db21d128e3252a5968cf49c39c706e5c6a, 트리 38d041fcbe4736cc8764b959a6ebbcdea6078723. 공식 257패치 ccf528d99a449241 및 엔진·잠금·메뉴 입력은 준비본과 같다. HWND 게이트에서 타 격리 앱 0개를 확인했다. Windows GNU 일반·격리 cargo check 및 단일 앱 릴리스 프로필 링크가 각각 종료 0. 저메모리 옵션 opt-level 0, debug 0, LTO 비활성, 링커 한 스레드와 기존 잠긴 오프라인 Cargo 그래프를 사용했다. 링크 시작 가용 물리 3,740,549,120바이트, 커밋 여유 32,087,179,264바이트, 경합 컴파일러 0.

실제 --list 843개 중 정확 HWND 7개를 별도 폐기 프로세스로 실행했다. 통과 6, 실패 1, 미등록·시간 초과 0. 이력 복원, 기존 정확 비교 이동, 두 과거 버전 비교, 두 업무 재연결·해제, N032, N021은 통과했다. approval_submission_history_jumps_to_exact_budget_cell_in_both_formats는 종료 101. 최초 실패는 window_history_pair_test.rs:86:13의 소유 이력 모달 드라이버 완료 단언이며 상태줄은 Some("문서를 저장했습니다.")였다. verified와 남은 단계의 어느 조건이 어긋났는지는 로그에 없다. 새 명명 결과의 2행 2열 이동과 양형식 전체 검증은 미입증이다. 기존 비교 이동 시험 결과와 분리한다.

별도 비GUI document_history:: 두 표적 모두 통과했다. 21차 OS 33이 발생했던 양형식 이력 바이트 비교 및 native_workspace_history를 각각 1개씩 실행했다. R01 독립 공개 소비자는 정확 후보의 앱 rlib로 작은 링크를 생성했고 HWP·HWPX 각각 다른 편집기 버전·과거 버전 거절과 정상 저장 영수증·재열기를 통과했다. 기존 207개와 준비본 기록 8개를 합친 보존 대상 215개의 SHA-256은 주·비GUI 실행 전후 모두 같았다.

| build/nr26/batch22-final 산출물 | SHA-256 |
| --- | --- |
| product.tar | 09695305c833d6298a61fcbc094e728ecc5d4ca431c333f55d5192e2a8f97bd6 |
| isolated-app-tests.exe | b8d4fb387508afe694ba0cd2e15a3756c656f40af37c991a4fa52ea7430ce4b4 |
| type-regular.log | ddea56b6eb9e0ad15a0774316539c4074704585b407a369ba605e1ada404a1bf |
| type-isolated.log | f0d02c5583f51c6004a5be9a7a65d6cbebf8ae3487217aef5a8c3a9dc4b7d964 |
| cargo-test.jsonl | 926cc97b5fecec3f6364730fe7dcf3c79f6eafd09395c71269e103fd0390d076 |
| hwnd-driver.log | d38e9865f4df84d6a01715b0bc2b3e9f54f2477f86a597ea85b1001f2b397629 |
| test-list.log | aece7f01a6d5e05692134e11de0d4c1d8a63c93fae48e823bf74d010756c7a8c |
| 새 결재 제출본 표적 stderr | 4cbe690ab988b53d5a6441dc300e8f1487046f0fdcdbfbc5f25fa79c26357076 |
| optional-lib.exe | 101daf13c658220963a6cf38c63fcbc0bc181024e7e1014f07713f2d5fdad1e8 |
| 이력 저장·비교 로그 | e86e1aa0016e142a4a90bd4cc1d9075184e381fa9d8a9494c855106ab7d2011a / 204b838626334b03e592b0a71258bde8cdfc0723d40e387c9572004f6f57156d |
| R01 EXE·stdout | 0f3cce92d08a5870a4a6ae134181352dd3b752d277191e24d7b8fbe4b8ce61c5 / 408b985202c33b5136aef74654758d5eeb1042b636433babcc6ca53b2776d56b |
| preserved-before / after / after-optional | fb4ed4d8cb5f0fccbc45ad231c96c40ca55c52be62ec08803fac16f6d707b088 |

G039 머리말과 참고 갱신 방문 수, 정규 설치, 한글 2024, 물리 장치와 외부 서비스는 미실행이다.
