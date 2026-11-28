# NR-26 113차 독립 검수

기준 `e9018acd20ea3b60e930608473c68116b1564428`에서 N011 `4fbf58c2c6697e9913f71d03b85a37636697f944`, N031 `2c61b819e4aba5e73d58134a285bfc4ba9769b79`, N037 `14ec246444c7e27fc9003b3e5387880dabc6830f`의 원시 패치를 순서대로 적용했다. 후보 `8781a2961e61a5bb02bcfac54678bd0ee82fe57e`, 트리 `0a719108cb9ab057cf80e39824a1acb90c286be3`, 아카이브 SHA-256 `edb07f846cc07c831118c71bcb2ad42f8b7371179e41482ea733cf4af30040d3`. 후보 원시 SHA-256과 중간 트리를 기록한 `provenance.jsonl` SHA-256 `5cfd9bb16cdebbe7c489faeb269c0c87adc5ddd12bf416e4bf6358c1ce6f7128`.

정규 259 `41f7050456583572`, 매니페스트 SHA-256 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`. Windows GNU release, locked/offline/jobs 1, 별도 Cargo 엔진 식별과 합성 프로필을 사용했다. 격리 앱은 `native-isolated-desktop-tests,model-loopback-tests`. 앱·엔진·래퍼는 해당 동결 사본에서 `fresh=false`였고 앱 SHA-256은 `01541d198bc60b4c797d8592c4b3f2c352ec029d951cde7c1365ad4da90ac6ec`. N011 파일 EXE는 같은 절대 소스의 방금 빌드한 259 엔진·래퍼를 재사용했고 파일 EXE 자체는 `fresh=false`. SHA-256 `ed7ebdacb7ef353746c2193f6cd64fa2a4898c39796b9cbc82118a4befc6b98d`. 두 EXE는 별도로 봉인했다.

| 정확 시험 | 실제 실행 | 종료 |
| --- | --- | --- |
| `n011_two_portable_copies_preserve_shared_shapes_and_first_import` | 1 | 0 |
| `n011_hwpx_style_copy_reimports_only_with_matching_next_definition` | 1 | 0 |
| `window::window_model_agent_test::window_local_chat_test::n031_verified_completion_does_not_follow_switched_tab` (`--ignored`) | 1 | 0 |
| 같은 모듈 `n031_applied_read_range_verification_failure_is_not_replayed` | 1 | 0 |
| 같은 모듈 `n030_read_range_edit_requires_separate_transmission_and_application` | 1 | 0 |
| `reference_selection_dialog::linked_file::tests::registered_reference_generation_requires_a_new_citation_and_approval` | 1 | 0 |
| A022 `native_openai_a022_deletes_only_direct_header_or_footer_both_formats` | 부모 1, 자식 1, 경로 16/16 | 모두 0 |
| R12 `r12_external_workspace_switch_releases_first_cell_read_click` | 부모 1, 자식 1 | 모두 0 |
| N024 `n024_synthetic_connection_follows_win32_owner` | 부모 1, 자식 1 | 모두 0 |

N011 새 시험은 네 HWP/HWPX 출발·대상 조합, 이름 충돌 시 무변경, A/B 공유 모양과 다음 스타일, 재열기와 원본 바이트 보존을 검사했다. N031은 합성 루프백에서 탭 전환 뒤 이미 검증된 완료가 새 탭에 적용되거나 같은 승인이 재전달되지 않음을 검사했다. N037은 같은 등록 파일 ID를 유지한 채 파일 SHA를 바꾸자 이전 인용이 거절되고 새 인용과 승인이 필요함을 검사했다. 외부 서비스와 실제 계정은 사용하지 않았다. 개별 등록명·명령·종료·stdout/stderr SHA를 담은 `batch113-product/results.json` SHA-256은 `378824ce90ab5cf85a2bb2b84a6d958a0389cf586a6d5577104385e41950aa69`.

## 별도 A021 258 authority matrix

패치 SHA-256 `327683ef0d1346b57e3d2b8f1e813add7d669399115a3961297f192fda9e2ce1`. 정규 258 폐기 사본에서 `src/model/raw_provenance.rs`의 시험 영역에만 적용했고 파일 SHA-256은 `542852849763454d4394be7de91ee03c395ce2e18bea42a4c860071942b84cf8`였다. 엔진 자체 Cargo `--lib`는 `async-trait v0.1.92`가 오프라인 캐시에 없어 종료 101이었다. 로컬에서 그 잠금 버전의 crate 아카이브를 찾지 못했다. EXE, 등록 목록 및 실제 실행은 0건이다. 이 회차는 mask/window scope, origin, context 또는 seal에 대한 새 실행 결론을 제공하지 않는다. 최초 stderr SHA-256 `25197b5dccf6699e95fa9072483fa58efcf198860cf247b9ab8ba534d1cb00e8`. 원시는 `build/nr26/batch113-a021`에 있다.

공식과 폐기 엔진의 각각 2,118개 파일을 대조했다. 112차 최초·재시도 원시와 봉인 EXE 104개, 113차 합성 시료 62개를 전후 비교했다. 정규 앱과 N011의 개별 원시 출력은 build/nr26/batch113-product에 있다.

프로젝트의 `build/nr26/preserved-batch113`에 정규·진단 원시와 두 실행 파일을 포함한 107개를 복사해 지문을 대조했다. 검토 목록 SHA-256은 `cef3304cc42f1450d33a248ac6894698670dfe7c3b3be0146d7d599474eb61cc`다.
