# NR-26 19차 R03 추가 검수 준비

원래 19차 후보 defefd049f1ed081325787aaa7d86c1de50a3ae5에 b2b88d9adf2677085afa7720c82c4ff56d4b7ffd를 충돌 없이 추가했다. 고정 후보 e3efb850b9c3843e8ddb7560cc8a60327cfcafa7, 트리 9f375f08877505f2967576023d8c58dc27262056. 원래 19차 ref와 근거 커밋 f38a3927d7c4395a0464a3c56218e53e8c960cd1을 보존했다. git diff --check 통과. 기존 257패치 ccf528d99a449241의 준비 스크립트·잠금 파일·정규 메뉴 선언이 동일하다. 기존 감사의 294개 ID와 중복 0을 유지한다.

별도 build/nr26/batch19-r03에 새 아카이브와 전개본, 입력 영수증 및 실행기를 준비했다.

| 파일 | SHA-256 |
| --- | --- |
| product.tar | 2ab46bbb963de0ce371fa6b41fbe5fd5a0b9f81f6e51ede5e24d19830aa2b116 |
| preserved-before.json | 252eaf7004763a91fbab08b74702f3d60fc30f21b642e3efd1e1bf029c9f3843 |
| run-core.ps1 | d05921a8b8abc0ca682a4e1aedacba29567d8e091bb218fd4c79a3ad84e9c710 |
| run-hwnd.ps1 | 4e9690e41e5c07f68003ae9af0639f929f214029c8abbf006bb5c6e44ebf2265 |
| r03-filter-source.log | 82ef07e5160a85c0b715d70a007b1d488f9f9ddbd0f4a038b053568dbd50528d |

이전 20개 지문을 모두 대조하고 원래 19차 아카이브·영수증·실행기 두 개·메뉴 감사·표적 로그를 더해 26개 항목으로 만들었다. 원래 19차의 HWND 8개에 아래 두 소스 표적을 추가한다. 실제 모듈 경로는 새 바이너리의 --list에서 확정한 뒤 독립 폐기 프로세스에서 각 하나씩 실행한다.

- failed_first_frame_allows_startup_retry_with_the_same_profile
- partial_window_startup_releases_owned_menu_without_posting_quit

두 스크립트 PowerShell 구문 검사 통과. #16 완료 신호가 오면 새 경로의 run-core.ps1로 같은 257 Cargo 프로필에서 기본·격리 타입과 단일 앱 링크 및 위 표적을 검증한다. 현재 Cargo, 링크, --list, HWND 실행은 미실행이다.

## 고정 후보 실행 결과

#16 릴리스 영수증과 ZIP을 대조한 뒤 실행했다. 고정 e3efb850b9c3843e8ddb7560cc8a60327cfcafa7과 공식 257패치 ccf528d99a449241에서 Windows GNU release cargo check --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native 일반 구성 및 --tests --features native-isolated-desktop-tests,model-loopback-tests가 모두 종료 0이다. 같은 잠긴 Cargo 그래프·opt-level 0·debug 0·LTO 비활성·링커 1스레드로 주 격리 앱 한 개를 만들었다. 링크 시작 물리 4,448,780,288바이트, 커밋 32,595,648,512바이트, 경합 0개. 빌드와 --list 종료 0.

등록 839개 중 정확한 모듈 경로를 확인한 HWND 10개를 각각 별도 폐기 프로세스에서 --exact --include-ignored --test-threads=1로 실행했다. 통과 7, 실패 3, 미등록 및 시간 초과 0. 격리 실행기 종료 코드는 1이다.

| HWND 표적 | 결과 |
| --- | --- |
| native_openai_n007_append_title_binary | 실패 101 |
| native_openai_n007_append_title_xml | 실패 101 |
| native_nested_cut_confirms_exact_leaf_and_preserves_sources_in_both_formats | 통과 |
| n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats | 실패 101 |
| n014_first_text_box_selection_reopens_only_for_its_owner | 통과 |
| n014_middle_text_box_selection_reopens_only_for_its_owner | 통과 |
| native_left_column_macro_records_replays_and_undoes | 통과 |
| native_simple_column_macro_records_replays_and_undoes | 통과 |
| failed_first_frame_allows_startup_retry_with_the_same_profile | 통과 |
| partial_window_startup_releases_owned_menu_without_posting_quit | 통과 |

N007 양형식 첫 실패는 window_agent_simple_row_wire_test.rs:648:73의 called Option::unwrap() on a None value다. 저장·재열기 후 병합 배열과 테이블 너비 단언을 지난 뒤, 페이지 text run 전체가 기대 표식과 동일한 항목을 찾는 단계다. 동일 helper가 저장본과 기준본 검색 모두에 사용되고 원시 로그에 case·표식·대상이 없어서 어느 쪽 run이 없었는지나 저장 데이터 손실은 확정할 수 없다. N021 직접 셀의 최초 실패는 window_g019_test.rs:36:5에서 GetFocus() HWND(0x0)와 생성한 owner HWND의 불일치다. 조합키 액션 전이라 직접 셀 계약은 미확인이다. 별도의 양형식 중첩 셀 표적은 통과했다.

동일 프로필에서 추가 비GUI 빌드를 한 잡씩 수행했다. N037 openai_reference_tool_text_is_not_an_apply_candidate는 합성 localhost 응답의 텍스트·도구 혼합 거절로 1/1 통과. manual_simple_table_column의 left_column_recording_replays_and_preserves_legacy_shape 및 column_publication_rollback_preserves_grid_text_and_undo는 각 1/1 통과. G039 직속 머리말·N007 래퍼 독립 실행과 N014 라이브러리 표적은 미실행이다.

| 산출물 또는 로그 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 7fd480a48f57f712702c4bcdef3ad7a193a4bfd2320365278ad24d4cbf52cf6b |
| type-regular.log | a75c2545fa3c21a3cf7aa5bbd47a4a5194b1a868ac344f27706898228f555363 |
| type-isolated.log | 425bc26c5d6392b2904927bb015418381491bd22daf32d4d93dc88c4ff2abdfe |
| cargo-test.jsonl | be683ca8382db73d39eff2f9caf5b1b7be3dcad85e8a264e7ead7e269ef81a43 |
| test-list.log | aae34455406376a97f9ae6b0e82a3473789c6eaddad163edd09489053e009463 |
| hwnd-driver.log | a95454b13acd8421de11b392704f92d791df9753f0223fc3ffccaceb0355736e |
| N007 HWP stderr | de4200fcc26f4e56d0d807c418589ff616616f00b7b81fa045d0e5d34f6ed84c |
| N007 HWPX stderr | 15edea0cd068e9f2a5ab8485e5b759d102a0d0940078d0c6a6f310189296d235 |
| N021 직접 셀 stderr | 1695b9851d715711c9a43570fb7b2f17fcb1455f822811b28b8ee31044e880b7 |
| optional-lib.exe | a00cd3e57905ede18db082ac71ce1e43e58c5474a1d1dd399f77c1fb2d61f9f6 |
| optional-file.exe | 94c967131afd4c8076e18550183550e71a16f76b19f447723d021b2ab87f95c7 |
| N037 개별 실행 로그 | 97a5daaa903275b1b1471d5604ac75cde321d4b81bc7a1637e1d7e0074416e26 |
| N038 왼쪽 파일 로그 | 3659b38b739a128e582747a1d25aa5375ddc5a56607f2799749d2cc17d3c85a5 |
| N038 오른쪽 파일 로그 | 35c136f5c400f1117017bc7cf8859475fc28e8eb08f6e04f750298a139f70c2e |
| preserved-before / after / after-optional.json | 252eaf7004763a91fbab08b74702f3d60fc30f21b642e3efd1e1bf029c9f3843 |

기존 15·17·18차 및 원래 19차의 26개 기록 지문은 주 실행 및 추가 실행 후 모두 일치했다. 별도 정규 설치, 한글 2024, 물리 입출력과 운영 계정·모델은 미실행이다.

## 스키마 1 추가 회귀와 통합 범위

같은 `optional-lib.exe`를 SHA-256으로 대조하고 `view_preferences::text_box_view::tests::textbox_paragraph_view_preserves_schema_one_and_rejects_mixed_contexts`를 폐기 프로필에서 정확 실행했다. 1건 통과했다. 로그 `build/nr26/batch19-n014-schema-bfb50fe28c3c4048a4a4c44b1cfdb768/exact.log`의 SHA-256은 `cc06e89efe04af888ee4167991b845eb83b74cca01d56a7743586128b339c88b`다.

글상자 첫 문단 `fd488cdd1`, 왼쪽 빈 열 매크로 `8ecd361d8`, 혼합 응답 거절 시험 `a541f961e`, 시작 실패 복구 `d0db221fe`를 로컬 main에 반영했다. 이 변경들의 제품·시험 파일은 고정 검수 후보와 같다. 표 병합과 셀 단축키는 추가 검증 중이다.

## N021 직접 셀 동일 실행 파일 재시도

같은 19차 실행 파일과 새 폐기 프로필로 직접 셀 표적을 다시 실행했다. 창을 만든 뒤 `GetFocus()`에서 HWND 0을 반환해 종료 코드 101이 나왔다. 첫 프레임과 단축키 입력 전에 중단됐으므로 직접 셀 편집 동작은 미판정이다. 최초 실행과 이번 재시도를 모두 보존했다. 같은 파일의 18차 통과 기록과 대조해 드라이버 초기화 조건을 확인 중이다.

`n021-direct-focus-retry`에서 명령 SHA-256은 `e49c08980eb694a1a785f2680da9927ad405bce4d5db7600506d2f33b11ee63a`, stdout은 `6fc6cb9c966ef8d57403f1e95ebd8e2b90d9a90facbaaed26b35d6cb9f2a5c32`, stderr는 `ed52d2ce377cc2ea3a06731743032c9051b2deb8846178f2a1e3f517cde576cc`다.
