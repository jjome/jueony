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
