# NR-26 112차 A022 메뉴 보정 재검수

후보 `d38cf6abde1b48a231fe8b605a062093f842459b`, 트리 `29ddc3a95204bf26db26558b0c0089eac1cc5996`, 직전 기준 `7679e22478778b898944c951ff00f01f32a916b5`. diff는 `document_menu.rs`의 시험 목록과 단언 문구만 바꾼다. 1865/1866 미설치와 1867/1868 설치는 메뉴 핸들 열거에서 각각 검사한다. 제품 동작은 같다.

공식 준비 259 `41f7050456583572`, 매니페스트 SHA-256 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`. 111차 폐기 제품 절대 경로, Windows GNU release locked/offline/jobs 1, `native-isolated-desktop-tests,model-loopback-tests`를 사용했다. 빌드 동안 해당 시험 소스만 바꾸었다가 복원했다. A021 진단 소스를 이 후보에 적용하지 않았다.

## 최초 실행

111차의 Cargo 구성 `rhwp.codegen-units=248`을 그대로 썼다. 엔진은 `fresh=true`, 래퍼와 새 앱은 `fresh=false`. 새 EXE SHA-256 `84d07021bc2299b8dc4e9ca26a8daec678cff8cc3212ac341c168f4bf4cf1362`.

메뉴 exact 1건과 로컬 삭제 exact의 부모·자식은 통과했다. 합성 provider는 앞의 HWP 8개 경로를 지나 HWPX 직접 머리말 취소 진입에서 종료 101이었다. 첫 실패 필드는 저장 그림자 사본 재열기 page index 1의 `text_run_count`이고, `PreflightReadback` 실패 뒤 응답 모델 검사가 이어서 실패했다. 9번째 경로는 진입했으며 뒷 7개는 미도달이었다. 최초 stderr SHA-256 `758c109003b22fb73a57669ba259b29a0722b7c7cd02c858bcd8d5584a67f833`. 동일 소스의 캐시 영향을 분리하기 위해 정규 엔진과 래퍼를 새로 컴파일하는 재시도를 별도 경로에 보존했다.

## 정규 259 재컴파일

같은 후보와 경로, 같은 release 설정에서 엔진 아티팩트 식별용 `rhwp.codegen-units=246`으로 재시도했다. 빌드 종료 0, 4분 08초. 엔진·래퍼·앱은 모두 `fresh=false`였으며 111차 폐기 제품의 정규 259 및 앱 절대 경로를 확인했다. 봉인한 새 EXE SHA-256 `0ec0633aa1a71280a5f427771ca0279318fd294beedf3e8c44e0be7966078a91`.

| 등록 exact | 실제 실행 | 종료 |
| --- | --- | --- |
| `document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands` | 1건 | 0 |
| `window::window_model_agent_test::story_creation::native_openai_a022_deletes_only_direct_header_or_footer_both_formats` | 부모 1건, 자식 1건 | 둘 다 0 |
| `window::window_model_agent_test::story_creation::a022_regular_ai_menu_deletes_only_the_confirmed_direct_story` | 부모 1건, 자식 1건 | 둘 다 0 |

메뉴 핸들 열거 전체를 통과했다. 삭제 1867/1868 설치 및 생성 1865/1866 미설치를 검증했다. 합성 provider는 16/16에 도달했고 원본 바이트, 상속 요소, 저장·재열기, 한 번의 Undo를 검사했다. 합성 서버는 IPv4 localhost만 사용했고 외부 제공자와 실제 계정은 사용하지 않았다. 첫 실행의 HWPX 재열기 실패는 새로 컴파일한 실행에서 재현되지 않았다. 첫 산출물이 어느 엔진 바이트를 링크했는지는 직접 확정하지 않았다.

원시 결과 SHA-256 `14448587b9484b0dedaeba521b982a010e2d8f0bed9a70002e7f7a4bf5ea3be3`. 111차 메뉴 원본 파일의 복원 SHA-256, 기존 원시·봉인 EXE 49개, 합성 fixture 62개, 공식 및 폐기 259 각각 2,118개의 전후 지문을 확인했다. 최초 원시는 `build/nr26/batch112-a022`, 재컴파일 원시는 `build/nr26/batch112-a022-fresh`다.

최초·재검수 결과와 봉인 실행 파일을 `build/nr26/preserved-batch112`에 보존했다. 기록 98개의 목록 SHA-256은 `9e9e10d1d3111d75ad4910435353503940c647f1cc5492b55ca052934e706e29`다. 통합 후 표준 `Build-RhwpWrap.ps1 -Action Prepare -Component Editor -Offline -Jobs 1`로 로컬 기본 259를 준비했고 기존 258 준비본은 보존했다. 기본 매니페스트는 검수한 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`와 일치했다.

체크리스트의 A022 승인 범위에서 실제 메뉴, 직속 선언 식별·포커스·저장·재열기·원복을 확인했다. 같은 문서의 빈 머리말 생성에서 관측한 A021 저장 줄 판정은 별도로 추적한다. [111차 독립 진단](nr-26-batch111-story-ownership.md#a021-258-writer-진단)
