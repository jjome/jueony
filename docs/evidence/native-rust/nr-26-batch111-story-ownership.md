# NR-26 111차 A021/A022 독립 검수

A022는 AMD 수정이 포함된 동결 `7679e22478778b898944c951ff00f01f32a916b5`, 트리 `31cadbf049272aa25bd12f2dc4730364f0354356`에서 실행했다. 정규 등록 `cfd6e2798a221c52d4c77cd9eb6f550c8ff06166`은 동결 소스의 조상이다. 공식 준비 259 `41f7050456583572`, 매니페스트 SHA-256 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`. 정규 258과 비교했을 때 2,116개 파일이 동일했다. 제품 엔진의 변경은 `src/document_core/commands/header_footer_ops.rs` 한 경로였고 SHA-256 `c765f1f28ec32d93bf2b6bbee4f6f873c092679df18f17b4d8e4bdffac217c8a`를 확인했다. 매니페스트 변경은 별도로 기록했다.

A021은 기준 `0fb66a074e22fb6e3bb102457de38696e7f6addb`의 별도 폐기 소스와 정규 258 `bc7528ec27af3a28` 사본에서 검수했다. 래퍼 raw XML probe SHA-256 `57303831acaf3e074ae51e3f7a42c24388b5afe4adfa7873e9387b13f22733f0`, writer 진단 패치 SHA-256 `b99d83d3bbcb68ab5c181e463d11949a32aad65888b924596fb5e3e307f1cb73`. 적용 확인과 적용이 모두 종료 0이었다. writer 패치는 엔진 내부 두 파일만 바꿨다. 섹션 1의 첫 본문 문단을 합성 시료로 관찰하며 판단 조건은 불리언으로 보존했다.

Windows GNU release locked/offline/jobs 1과 기존 단일 Cargo mutable target을 사용했다. 259 앱과 258 진단은 Cargo의 별도 rhwp 아티팩트 식별자와 별도 절대 소스 경로를 사용했다. 런타임은 폐기 합성 프로필에서 실행했고 A022 provider 시험은 로컬 합성 루프백을 사용했다.

## A022 정규 259

엔진·래퍼 모두 해당 259 사본 절대 경로에서 `fresh=false`였다. 테스트 EXE SHA-256 `a1d25e9cd8ea3eb8911076c33bbb2857df367a39e3a5ae1972e1eb7bbc85cddd`.

- `window::window_model_agent_test::story_creation::native_openai_a022_deletes_only_direct_header_or_footer_both_formats` 부모 1건·격리 자식 1건, 모두 종료 0. HWP/HWPX × 직접 머리말/꼬리말 × 취소/오래된 승인/동일 바이트 파일 교체/적용의 16개 표식이 모두 기록됐다. 상속 요소, 원본 바이트, 저장·재열기와 한 번의 Undo 단언을 완료했다.
- `window::window_model_agent_test::story_creation::a022_regular_ai_menu_deletes_only_the_confirmed_direct_story` 부모 1건·격리 자식 1건, 모두 종료 0. 합성 로컬 승인 삭제 경로다.
- `document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands` 실제 1건, 종료 101. 실제 메뉴 핸들 열거에서 1867/1868 등록과 1865/1866 미등록 단언(826–827행)을 통과했다. 이후 일반 등록 목록의 `ids.contains(&id)`(1021행)에서 실패했다. 목록에는 앞에서 부재를 요구한 1865/1866도 포함돼 있다(910–911행). 원시 panic은 해당 반복의 ID를 출력하지 않았다. 전체 메뉴 exact는 실패로 집계한다.

A022 결과 SHA-256 `94b531cdbedb12315ab39b39bc2f6683c668ef5030151319d1c11c6ff9286279`. 메뉴 첫 실패 stderr SHA-256 `d88f778305c2ec1586a377dfd97f90ba550798248567d804c6f4d60143636442`. 달라진 제품 정책이나 메뉴 단언은 없다.

## A021 258 writer 진단

엔진·래퍼 모두 해당 258 진단 사본 절대 경로에서 `fresh=false`. EXE SHA-256 `4ea036a4d946b1cd9b0b186c72e842808b65d78e1e0f1b193cff652465b36f2f`. `RHWP_A021_WRITER_PREDICATES=1`에서 `rhwp::header_footer::tests::a021_created_header_screen_run_owner_after_reopen --exact --test-threads=1 --nocapture`는 1건 실행, 종료 0이었다.

| 관측 | HWPX 무편집 | HWPX 머리말 생성 뒤 |
| --- | --- | --- |
| 모델에서 bit 31인 줄 | 1 | 1 |
| source/axis 행 존재, 위치 축 일치 | 모두 true | 모두 true |
| frame context 있음, local seal 있음 | 모두 true | 모두 true |
| frame context 일치, local seal 일치 | 모두 true | 모두 false |
| 원본 synthetic 행 보존 인정 | true | false |
| completed native / fresh projection | false / false | false / false |
| IR 줄 XML 방출 | true | false |
| 직속 XML 배열 및 raw parser 행 | 1 / 1 | 0 / 0 |
| Screen 첫 run owner / 기준선 일치 | BodySource 유지 / true | BodySource 유지 / false |

HWP는 편집·재열기에서 bit 31 줄 1개와 Screen 기준선을 유지했다. HWPX에서는 원본 행과 위치 축이 유지된 상태에서 context 일치와 local seal 일치가 함께 깨졌다. writer가 해당 synthetic 행의 방출 조건을 불충족으로 평가했고, 저장 XML에 배열이 없었다. 두 조건을 독립 변형하지 않았으므로 각각의 기여는 분리되지 않았다. 진단 exact의 종료 0은 결함을 재현하고 판단 분기를 관찰했다는 결과다.

A021 결과 SHA-256 `a7982b290706ef1a9c66c177e429a1857440bcaaf5077d2fb51acdc5802a71ae`, predicate와 raw probe stderr SHA-256 `03da595a96688f240757d4580514b545d7f73b55a61d70aa7eebc5a008c191d9`. Cargo는 이전 A021 wrapper와 같은 mutable EXE 경로에 새 바이너리를 생성했다. 이전 영수증과 원시는 그대로 두었으며 111차 바이너리는 별도 이름으로 복사해 지문을 확인했다.

공식과 폐기 엔진의 각 2,118개 파일, 기존 원시·영수증 254개, A022 합성 시료 62개의 전후 SHA-256이 일치했다. 원시 경로는 build/nr26/batch111-a022와 build/nr26/batch111-a021이며, 지문 인덱스 build/nr26/batch111-raw-sha256.json에 77개 기록이 있다. 인덱스 SHA-256 21a90c8c398e82757a753412d7cfc78588f7c9d93b11f5cae754063391028225.

같은 77개 원시를 프로젝트의 `build/nr26/preserved-batch111`에 복사하고 원본 크기와 SHA-256을 대조했다.
