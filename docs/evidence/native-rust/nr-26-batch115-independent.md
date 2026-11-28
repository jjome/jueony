# NR-26 115차 A021, G132, N031 독립 검수

정규 259 `41f7050456583572`, 매니페스트 SHA-256 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`. 각 범위는 별도 폐기 소스와 합성 프로필을 썼다. Windows GNU release locked/offline/jobs 1 빌드를 단일 mutable target에서 순차 실행했다. 고정 합성 시료와 원시 자료는 별도 경로에 기록했다.

- A021은 114차 ZIP proof 소스에 생성 ID witness 패치 SHA-256 `ff6e88c386537ea043ba04e8066072b15e64123b15b604f7195668b181e9ebb1`와 분리 authority wrapper SHA-256 `934c776991c9902ee4c24ad46fdf95d3859f7c241bfcfd6ccde015fca761edb9`를 적용했다. 원시 `build/nr26/batch115-a021`.
- G132는 별도 259의 `src/renderer/layout.rs`에 trailing-spacing trace SHA-256 `c4d4e6d07c48e88ecdc86536fdd8a837c8646c4fc78330e12f82428264af5e20`만 적용했다. 원시 `build/nr26/batch115-g132`.
- N031은 기준 `bd7e3266c2f49632f05bd3f73fc6c5ddfb911722` 위 시험 후보 `ab70bf52f3838bd337bab1b289c63296cda8e8ff`, 트리 `f8efe30e25e20f7a96eb84eb1855278d3a845f2c`. 앱의 N031 시험 파일에서만 변경이 있다. 원시 `build/nr26/batch115-n031`.

## A021 생성 ID witness와 ZIP proof

정규 259 폐기 엔진과 래퍼가 새로 컴파일됐다. 봉인 EXE SHA-256 `ad43863985eca079aa61040908fd3569f4626dd1103e065af6683f37cf842e65`. `rhwp::header_footer::tests`의 `a021_created_header_screen_run_owner_after_reopen`, `a021_zip_identity_rejects_ambiguous_or_changed_body`, `a021_empty_story_append_source_authority_matrix` 각각 실제 1건, 모두 종료 0.

고정 두 섹션의 유일 직속 본문, 논리 주소, namespace, run·style·문단 모양·문자 오프셋, 원본 제어 및 리소스 비교와 생성 ID 순서(원본 직접 본문 1 → 편집 후 빈 머리말 하위 1 및 직접 본문 2)를 검사했다. XML 삽입을 제거하면 원래 편집 XML과 바이트가 같았다. ZIP 엔트리 집합과 대상 외 모든 엔트리의 풀어낸 데이터 SHA-256은 같았다. 공식 reader와 parser는 복구한 bit 31 행 전체와 저장 vpos를 읽었다. 보호 모델 비교, BodySource 및 기준선, 페이지 수·run·bounds·baseline·비텍스트 필드의 strict layout 세 비교가 모두 통과했다. 부정 대조에서 모호하거나 달라진 본문을 거절했다.

일반 writer가 저장한 HWPX는 여전히 직속 배열 0, 기준선 불일치였다. 조작은 합성 폐기 ZIP에서 수행한 진단이다. target 외 권한 행은 0개였으므로 `other_rows_preserved=true`는 여러 권한 행 보존의 실증으로 사용하지 않는다. 결과 SHA-256 `da24c58f851c8f00ee0f4d16c0550718973ddf4d976b6ade2c67d3f6ed0dbad3`.

## G132 trailing-spacing trace

별도 259 엔진을 새로 컴파일했다. 같은 Cargo 기록의 rhwp SHA-256 `efcde4391e198760d71da227b618b8dae3fc62ba847dca75034366a0c690c0f0`, serde_json SHA-256 `c3b4763862567f186a035214aa7630d6c6d454c9f9327d502bd6bd4ae064b21f`. 114차와 동일 probe SHA-256 `d73d2ebfe3c631f7093252a0c4e558a2c833669b433c2beca879597c50df93cf`를 직접 링크했다. 봉인 EXE SHA-256 `50fc852605f4fe061f0e6af3b7625e39e9e1f00437ca5ecc36026b89bb3f86ef`. 빌드·링크·실행 종료 모두 0. B93 두 fixture와 기존 진단 환경을 유지하고 `RHWP_DIAG_G132_HOST_TAIL=1`을 추가했으며 fixture SHA-256은 전후 동일했다.

기본/부모 캡션 × 병합/분할 네 조합 모두 owner 0/2에서 `composer` 경로가 선택됐다. raw spacing 600, tag 0x60000, `dirty_partition=false`는 공통이다. live와 prepared는 `session_edited=true`·`stored=false`로 8 DIP, sealed 재열기는 `session_edited=false`·`stored=true`로 4 DIP를 더했다. 앞쪽 두 Y 표식은 그대로였고 뒤쪽 두 표식은 sealed에서 −4 DIP였다. 관측한 분기와 수치가 이 합성 차이를 설명하지만, stored 분기에 영향을 주는 각 입력의 필요충분성은 분리하지 않았다. guard 또는 4 DIP를 완화하지 않았다. 원시 stderr SHA-256 `4c82cdf2cd9116680f2dfd9cd385eb425c1175fb3547ab09f98c9e85d60e6eb3`.

## N031 동일 파일 재열기

정규 259 앱 fresh 엔진·래퍼와 새 격리 EXE 링크는 종료 0. 봉인 EXE SHA-256 `be353935d62c5f3cbbab90d6f1f747499efd2affe6bd5b906f4204002cb52457`. `window::window_model_agent_test::window_local_chat_test`의 재열기와 탭 전환 표적을 각각 `--exact --ignored`로 실행했다. 각각 실제 standalone exact 1건이었고, 격리 데스크톱 작업 스레드를 사용했다.

- `n031_verified_completion_does_not_follow_reopened_document` 종료 101. 저장하지 않고 닫기 전후 원본 바이트, 재열기 새 DocId와 동일 파일 지문 단언을 통과했다. 최초 실패는 `window_local_chat_test.rs:402`, 재열기 직후 본문 선택에 대한 기대값이다. 현재 첫 문단의 합성 미승인 표식이 반환됐고 시험은 둘째 구역의 본문을 기대했다. 이 단언은 오래된 타이머와 승인 재전달 전에 실행되므로, 그 두 동작과 새 문서 Undo/업무 상태의 재전달 후 검증은 미도달이다. 최초 stderr SHA-256 `83576461ed7e0919a84894fefecda9bc70cabc519ea976e1568bd475880e202e`.
- `n031_verified_completion_does_not_follow_switched_tab` 종료 0. 기존 탭 전환 대조가 통과했다. 실행은 합성 루프백에 한정했다.

N031 명령과 원시 지문 `results.json` SHA-256 `5480e843f74bc56cf4e85a44fcfc81e3ddf2204c121c8b5559209f27bc5b69df`. 공식 정규 259와 폐기 사본들의 예상 파일 차이, 114차 봉인 및 원시 113개의 전후 SHA-256을 확인했다.

실행 파일을 포함한 110개 원시를 `build/nr26/preserved-batch115`에 지문으로 복사했다. 목록 SHA-256은 `926a98dd9e96ff7263c113d34488807439b06b42916aecf6386b398afb5624b7`이다.
