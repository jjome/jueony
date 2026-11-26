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

## N005 2×3 추가 준비

기존 1b9d10047ef59ef0aeb6cebe4561a55821344812와 계획 ref를 보존했다. 별도 ref에 b74c8404f5e37eb30eeba429a4dc400feb52bbc0만 충돌 없이 적용했다. 최종 후보 a30dff664a2ed8f3b1b28264e4578d4bd7dc6335, 트리 7693738af79f48bec0f7d8d842f2809929b13402. 새 build/nr26/batch25-n005/product에 전개했다. N005는 분할 메뉴 문구에서 HWPX 제한을 제거한다. MenuCommand enum은 바이트 일치로 294개 중복 0을 유지했다. 엔진 패치·Prepare·Cargo 잠금은 동일하다.

기존 458개 지문을 대조했고 기존 후보 아카이브·실행기·영수증·합성 시료를 포함해 471개를 기록했다. 최종 폐기 시료 네 파일은 기존 내용 SHA-256과 같다. native_openai_n005_hwp_2x3과 native_openai_n005_hwp_2x2를 앱 EXE의 독립 exact 표적으로 추가해 앱 필터 총 11개를 준비했다. 기존 257 래퍼 통과 5건의 범위는 독립 작업자 검증이며 이 후보 실행 집계에 넣지 않는다.

| build/nr26/batch25-n005 입력 | SHA-256 |
| --- | --- |
| product.tar | 863554c5b060692ad4f8c4e70b2a8f0362e648ae4050a545b72d3b035bdefeb9 |
| preserved-before.json | 513b1f459ea321af8de43b42c5f6c5529e52b6d31ad6b8121e8c91df59d346f6 |
| fixture-before.json | dd1195f61e8cad6ac7561b989f1a5e711cdc6fdfc992ce0824fcb2679f91d83b |
| run-core.ps1 | aa64fa796a2661a168619dd0a1269e1cc107445a7ad81916c3f493a095371d5e |
| run-hwnd.ps1 | 45f592e337fc16f098c6d5b45f0379671448fe6c3e0ec942d4791aa217a7ceb2 |
| run-macro-lib.ps1 | f9713bd9261d569809263ffc19397cee9b774dc33324f822bd7bca7f10e8b40c |

실행기 구문과 git diff --check 통과. #16 7942101f 릴리스 종료 신호까지 타입·링크·실제 등록 및 HWND·비GUI는 미실행이다.

## N005 포함 최종 후보 실제 실행

#16 정식 키트 종료 신호 후 고정 a30dff664a2ed8f3b1b28264e4578d4bd7dc6335에서 실행했다. 공식 257 엔진 ccf528d99a449241의 동일 잠긴 오프라인 Windows GNU Cargo 그래프로 일반·격리 타입, 저메모리 단일 앱 링크, --list 모두 종료 0. 링크 시작 가용 물리 4,510,810,112바이트, 커밋 여유 32,810,565,632바이트, 경합 컴파일러 0개. 메뉴 ID 294개 중복 0.

앱 등록 847개 중 정확 필터 11개를 합성 폐기 프로세스에서 각각 1개씩 실행했다. 11/11 통과, 실패·미등록·시간 초과 0. HWND 7건은 N023, 채팅 폭, G111, N031, N018 저장 재시작, N005 2×3·2×2이고, 앱 EXE 비GUI 4건은 23차의 승인·소유권·다이제스트·레이아웃 실패 재검증이다.

- N023은 96/144/192 DPI에서 실제 격리 창의 구분선 마우스 캡처, 폭 축소 후 캡처 해제·가운데 포커스, 폭 복원과 설정 바이트 유지를 확인했다.
- N031은 HWP·HWPX에서 본문과 배치의 두 승인, 표시 승인 중 합성 업무 왕복 뒤 결과 미표시, 편집·Undo 없음과 원본 보존을 검증했다.
- N005 HWP 2×3과 기존 2×2는 각 정확 HWND 표적에서 통과했다. N018 저장 재시작은 별도 프로세스에서 양형식 이력 초기화와 파일 보존을 확인했다.
- R01 전역 문서 ID의 이전 승인·다이제스트·레이아웃 실패 네 건이 정확 실행에서 통과했다. 같은 프로필의 별도 라이브러리에서 구역 매크로와 셀 기록·이전 스키마 두 표적도 각각 1/1 통과했다. 여섯 검증 중 승인 세 건은 아래 모듈 집계와 겹친다.
- 같은 앱 EXE에서 합성 비발송 agent_review::tests:: 모듈을 원래 ignored 설정을 유지해 실행했다. 23/23 통과, 실패·ignored 0. 정확 필터에서 이미 실행한 승인 세 건을 포함하므로 총합으로 중복 집계하지 않는다. 최초 실패는 없었다.

| build/nr26/batch25-n005 산출물 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 3c2ca14b4def1f003d08a4aab280457c4b4feaa86ee45da26324794a9f1306ac |
| type-regular.log | db0fe4b2bb1845a09a38bdda245919346aab6e248ce70d6ec55e326f3ace98ae |
| type-isolated.log | d13a1905430f75622e349346b7e7de2a77165404572081fdbce7fb1d89504d08 |
| cargo-test.jsonl | 92619c87fe0243de8758474f087e668694bc4bdc29e6ad22982e2bcb362c0e5b |
| hwnd-driver.log | c0eb05ce52b62399f26d51857f924c7648b84d3d48087f4742fbfb63fb821180 |
| test-list.log | 651229291ab91ded60d2457358719c92003254715b6879f839a76d81174a386b |
| N023 / N031 stdout | 7c6c69c5ef243bdfb2f6e43137a4c970e3767ad4f2e198667783c39ebc6007e0 / ed1208d8c96b13b50b86463b8f6c0bba4174d8f847ee788f2080b09b778cbeef |
| N005 2×3 / 2×2 stdout | 1f780d10502c6a2c82e5a86b20ae1176a3df52002fe8d16370e69aa63ed9c030 / cfd809f1acafcb8338716afd7fb1da71b25cf3e3cdfebaa66e4042752b4f1f9f |
| agent-review.stdout.log / stderr | 377ef9954953fbcf5e8e9fb34fbdafd333b26f4390e6f14cf7339b0373d23a47 / 7b46ff87c034533b603293a460854f1c51b59840765cd88ca48545a95d4a73e9 |
| optional-lib.exe | e94cd5ab161b9e26dbf4a093ba4715fe42bd74a520bb4d137f24329ecc7d0609 |
| 구역 / 셀 매크로 로그 | 0179442c320b0bd3a914ac77b496dea7338d9886dde73831ab36d288ff5907af / 32f25cb9ae977be9c438a64b946d4f2484fe1f0ba69e9eab45d1add0e01f3dd5 |
| preserved-before / after / after-optional.json | 513b1f459ea321af8de43b42c5f6c5529e52b6d31ad6b8121e8c91df59d346f6 |
| fixture-before / after.json | dd1195f61e8cad6ac7561b989f1a5e711cdc6fdfc992ce0824fcb2679f91d83b |

24·25차에서 선별한 보존 항목 471개와 별도 합성 시료 네 파일의 전후 SHA-256이 모두 일치했다. 정규 설치, 실계정·외부 모델, 한글 2024, 물리 입출력은 미실행이다.

## 기존 25차 라이브러리의 비GUI 확대 회귀

고정 a30dff664a2ed8f3b1b28264e4578d4bd7dc6335에서 생성한 기존 optional-lib.exe SHA-256 e94cd5ab161b9e26dbf4a093ba4715fe42bd74a520bb4d137f24329ecc7d0609를 재대조했다. --list 등록 확인 뒤 각 모듈에 새 TEMP·TMP·APPDATA·LOCALAPPDATA를 지정하고 별도 프로세스에서 모듈 접두사 --test-threads=1 --nocapture로 실행했다. 기존 ignored 설정을 유지했다. 실제 프로필·설치·외부 모델 및 새 링크를 사용하지 않았다.

| 모듈 | 등록 | 통과 | 실패 | ignored |
| --- | ---: | ---: | ---: | ---: |
| document_history:: | 2 | 2 | 0 | 0 |
| view_preferences:: | 25 | 24 | 0 | 1 |
| workspaces:: | 39 | 39 | 0 | 0 |
| document_compare:: | 8 | 7 | 1 | 0 |
| macro_store:: | 23 | 22 | 0 | 1 |
| reference_index:: | 4 | 4 | 0 | 0 |
| 합계 | 101 | 98 | 1 | 2 |

기존 보기 fixture 자식 시험과 임시 junction 권한이 필요한 매크로 시험은 기본 ignored였다. 소유 테스트가 시작한 자식 출력은 상위 집계에 더하지 않았다. 업무 ACL 사례는 기존 tempfile 하위 denied 경로만 사용했다. reference_index는 메모리 합성 자료 및 추적된 합성 fixtures/rag-evaluation만 읽었다. 바이너리에 고정된 빌드 절대 경로에서 읽는 코퍼스 24개를 정확 25차 전개본과 대조했으며 실행 전후 내용이 일치했다.

첫 실패는 document_compare::tests::validity_is_bound_to_each_open_host_and_revision_even_when_ids_overlap, 종료 101. document_compare.rs:827:9의 assert_eq!(left, right)에서 같은 revision 1의 DocumentId(36)과 DocumentId(37)을 비교해 실패했다. 기존 두 편집기의 ID 중복을 기대한 테스트 전제가 R01 전역 문서 ID와 달라졌다. 이후 공개 비교·잘못된 소유 편집기 거절·닫힌 문서 단언은 미도달이다. 제품 비교 경계의 실제 실패로 집계하지 않는다. 나머지 비교 7건과 이력 비교 2건은 통과했다.

| build/nr26/batch25-n005/module-regression 로그 | SHA-256 |
| --- | --- |
| test-list.log | 74bb5676071fff11009b2ba68c5b2ca6958ebc8e42601d5f320f3338b072f446 |
| document_history.stdout.log | c17a93d0e8d3ab7ae04f794927d31fef3367f460c58d4e6915aa780145d540a3 |
| view_preferences.stdout.log | e59f6fc8b82de51f28ce82386a50eeab3ee6022680bd2004b1689306f7331407 |
| workspaces.stdout.log | 4f8001d994944dac517819de6b3b0f5d00e5ce59503f2c79cc1ea783d65e8619 |
| document_compare.stdout.log | 0847b033f727244c9bb91788d3a8208a1e3d8d150b486d248729cc9f4681502d |
| document_compare.stderr.log | 5bfc30a3a7c708643611d368877d0a40d46d302021b1198239bfd453608cc392 |
| macro_store.stdout.log | 5011218842c228f7e672f732dec94cb437f3d7d904920112e62722bdff87cb54 |
| reference_index.stdout.log | 56cc63307e66e68f5abe83c2ecdb36510547c266766a2340a080b46b7db3109e |
| reference-fixtures.json | 60262d7536d7a3434ca73839434e9fecee56a66ed536736dd25490371d8e7a32 |
| preserved-after.json | 513b1f459ea321af8de43b42c5f6c5529e52b6d31ad6b8121e8c91df59d346f6 |

이전 보존 항목 471개와 실행 EXE의 SHA-256이 실행 전후 모두 일치했다.
