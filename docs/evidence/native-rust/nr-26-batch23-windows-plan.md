# NR-26 23차 Windows 통합 검수 준비

로컬 main d728e435e24753fa5f4a7dd6a511bfd4c73a2a6e에 dbd2c1bce, 3b7cea309, 8d792dddb, e2bc5b38b, b9b7ece60, 881c43dd0 순으로 충돌 없이 적용했다. 고정 준비 후보 4570b7adfa1b7fce56afb8627c869027b26b42f6, 트리 22d520b96ec38facb837f21272ec9b809bcd4268. #11 보완은 아직 포함하지 않았다. git diff --check 통과.

별도 검수 입력은 build/nr26/batch23/product에 있다. 공식 257패치 ccf528d99a449241, upstream 1a76570e833917d15817415a53c09ad61ab3203f, 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390. 22차 대비 패치, 준비 스크립트, 앱 Cargo.lock이 동일하다. MenuCommand ID 294개 중복 0. 1852는 ParagraphStyleAlignment다. 22차 완료 영수증 215개를 대조하고 실패 stderr·모듈·R01의 원시 로그와 EXE 등까지 298개 보존 항목으로 기록했다.

G039의 머리말 두 형식과 기존 본문 두 형식을 별도 폐기 시료 경로에 읽기 전용으로 복사하고 제공 원본과 복사본의 SHA-256을 각각 대조했다.

| 합성 시료 | SHA-256 |
| --- | --- |
| header.hwp | e88f9b4ec742d940014f4183e37213744c41fffcca0e3846d647f2595a361c76 |
| header.hwpx | 9ae558144bb0242c9f8fb92c1a5e477c2a45aedf79e7b6d888e4ae825f63bdad |
| source.hwp | 921a959e5bd9816eed80c67f18c8316c32f3001bd5f0eeea303511dfab13573c |
| source.hwpx | 047f0039f89e5cd048cb9896517b527ab828d4186dcf2f068275f25edc8d2ca0 |

| 입력 및 실행기 | SHA-256 |
| --- | --- |
| product.tar | c834a4cd27d0532a9f1a6c680bbf2554846611be85accf1fd62f124193b6996b |
| preserved-before.json | f0f21fdbcac53e44b2a9d32231ff169ec0cfd145f1c08b8b78b21a66cb0f8a1b |
| menu-check.log | f3dc745a18cc7c733934e60d1abdc1467898c57061f94882e8e03b665271340b |
| filter-source.log | 60c0f5a31516740be171435cc744ae7c94a17a8f8b6e96fd3e64046d8a051bd8 |
| fixture-before.json | 1d073bb915edadcb2ec5e601832e4f74011a02d5da7a8e5bbee585c57d168b2c |
| run-core.ps1 | ca78ebba5a8ffbb586fb3713445e4c6cd5827bf28a648cd3368b16a91fcafb4a |
| run-hwnd.ps1 | 496543f3467bde0eec90d48e9c7979ee3d6ffda8a8cd8da705da45c8e0ca3695 |

예상 HWND 8개는 g039_native_header_style_alignment_hwp/hwpx, g039_native_style_alignment_hwp/hwpx, approval_submission_history_jumps_to_exact_budget_cell_in_both_formats, native_linked_reference_refresh_dispatch, native_three_source_auto_refresh_keeps_order_and_recovers_from_budget_stop, linked_folder_relink_preserves_root_and_rejects_old_citation이다. 실제 --list에서 전체 모듈명을 확정하고 폐기 프로세스에서 하나씩 수행한다. 실행기는 JUEONY_G039_SYNTHETIC_FIXTURES를 전용 경로로 지정하고 네 파일 전후 지문을 확인한다.

Windows GNU release cargo check --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native와 격리 구성 --tests --features native-isolated-desktop-tests,model-loopback-tests를 준비했다. 기존 일관 Cargo 그래프·257 엔진·저메모리 설정을 재사용한다. PowerShell 구문 검사 통과. #11 후속과 비경합 슬롯 확인까지 컴파일·링크·실제 등록 및 표적 실행은 대기한다.

## 최종 후보의 실제 실행

준비 후보에 65f79ef347f76a9a336d3d2448143247c1a622cf만 충돌 없이 추가했다. 고정 3b6115220fcc750cc9eae37023cab82e74a55854, 트리 4a6e3e9a1a9f70c2f3e2f7a438c95ec14cbe8941. 공식 257 엔진·Cargo 입력과 메뉴는 준비본과 동일하다. Windows GNU 일반·격리 타입, 잠긴 오프라인 저메모리 단일 앱 링크 및 --list 모두 종료 0. 링크 시작 가용 물리 3,667,980,288바이트, 커밋 32,508,780,544바이트, 경합 컴파일러 0개. HWND 시작 시 다른 격리 앱 0개.

등록 845개 중 정확 표적 8개를 별도 폐기 프로세스에서 하나씩 실행했다. 통과 6, 실패 2, 미등록·시간 초과 0. 기존 G039 본문 HWP·HWPX, 이름 붙인 결재 제출본의 양형식 이동, 비동기 참고 갱신, 세 자료 갱신 및 재연결·해제가 각각 통과했다.

G039 머리말 HWP·HWPX는 모두 window_g039_style_alignment_test.rs:119:5에서 ChangeRevision: target mutation hook did not reach the expected state로 종료 101. 이 단계의 소유 팝업·승인창 전후 문구와 앞선 취소·교차 탭 단계는 통과했다. 승인창의 합성 x 입력과 리비전 증가를 함께 요구하는 단언이므로 어느 값이 실패했는지는 로그로 구분되지 않는다. 이후 실제 적용·Undo/Redo·같은 형식 사본 저장·재열기 단언은 미도달이다.

결재 제출본은 HWP와 HWPX 모두 동일 명명 결과에서 실제 버튼으로 1구역 1쪽 2행 2열로 이동해 셀 포커스와 시작 캐럿 위치까지 확인했다. 각 형식의 이전·현재 문서 지문은 원시 stdout에 있다. 비동기 참고 갱신은 오래된 선택 거절, 두 번째 REPLACED 검색 완료, 새 발췌 표시와 취소 후 비발송까지 stdout으로 확인됐다.

| build/nr26/batch23-final 산출물 | SHA-256 |
| --- | --- |
| product.tar | afd052006afa09344add0995eb73bb39ff4c93dc038d001cd30b2826ada11d93 |
| isolated-app-tests.exe | f3f7be4320b15defa66784b62c2f1fd7627f4c82e18d85ef1e8ef5c48ab49a98 |
| type-regular.log | bcc609db7dd67e3f52e5d4433fa7a854196f8f56eab2601cacae7bfe2760bd5d |
| type-isolated.log | 0ff3f8c853225e72d2bd0d179496f3e167870168f393a63471aeb2f6c3fa4b24 |
| cargo-test.jsonl | 36926845ae7f2cf0db9cdf98e9947c57b8f31178e7966dea21447a2e91f553a6 |
| hwnd-driver.log | 3199da204eb22074f4acac864ff11d2b7810636f9938edcceee1d0834a3ac0f4 |
| test-list.log | a032f4f947d573f3b21ef09e2228d6293f756c25c444aa3c38ff020a8a9012af |
| G039 머리말 HWP·HWPX stderr | 97e9492f543e9dececd49fa4c18db7d0cc866d5d760392e8b670209a2a3c0a98 / d61fb751996dc530019504fca80ff88652f33b1aef9c004249d8ced4a32b04e5 |
| 결재 제출본 양형식 stdout | 173f522b7cb4c4d794b229a04f8cc1a3bf409a3509ae8ccdbefff53d792afdd6 |
| 비동기 참고 갱신 stdout | 467b351d21d4b5f41f59ee1a5d7a110097801ebe0620a1cffa07676899761dca |
| preserved-before / after.json | 9bc3c4a351ddba887bef487fb8d6d683a9e1fc7036c7651ce793dcd8066a99e1 |
| fixture-before / after.json | 3b387b90e33c3e0ff008ab90928be81390f7434b80b41c9a9ec60d968ce33a7e |

기존 298개와 준비본 기록 11개를 합친 309개 보존 항목 및 실행에 사용한 새 합성 시료 네 파일은 모두 실행 전후 SHA-256이 일치했다. 실제 한글 2024, 운영 계정과 외부 모델, 물리 장치 및 정규 설치는 미실행이다.
