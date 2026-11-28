# NR-26 116차 N007, G099, A021, G132 독립 검수

정규 259 `41f7050456583572`, 매니페스트 SHA-256 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`. 공식 사본과 각 폐기 엔진의 실제 차이, 이전 115차 원시 및 봉인 EXE 111개를 SHA-256으로 확인했다. Windows GNU release locked/offline/jobs 1로 세 빌드를 한 mutable target에서 순차 실행했다.

앱 기준 `91354724f64c66e4aa97bcc7faac5acfc61e2773`, N007 `8aed15662493155886820d85ba5b35b84aad4306` 뒤 G099 `03eb28c5d547450d909b3d36986d904eb90d3511`를 적용했다. 동결 `8f53ecb5bc883e4d421c741b3fde2652ddf7048f`, 트리 `f28fb2fb0d03f0fef8e37d6fb9c62f59f5d9abef`, 아카이브 SHA-256 `7b0c639ff33e8e93f8ebb72323a68b68b200ca7f21fa8d4773ff89aa61876156`. 앱은 일반 제품 소스의 테스트 구성 `native-isolated-desktop-tests,model-loopback-tests`를 사용했다.

A021은 115차 ZIP 및 authority overlay 복제에 writer 입력 패치 SHA-256 `4c66f5312780ed42de3d62903abdeef11d2d929bd5bd8e6b9f82c7e11e6806c6`를 적용했다. G132는 115차 trailing-spacing trace의 별도 복제에 gate 패치 SHA-256 `03077eaa2b01f29cec6d12dc8b880cdbab41e1543777857fe7c1a3e9c7553b66`를 적용했다. 각 패치는 적용 전에 확인했다. 정규 앱에는 두 엔진 패치를 넣지 않았다.

## 정규 앱

fresh 엔진·래퍼와 격리 앱 링크 종료 0. 앱 EXE SHA-256 `d4c2512dd776886ca4ef8f683b39346075537007f5dd9f244802abe233f69fb3`. 두 exact는 각각 실제 부모 1건, 격리 자식 1건을 실행했다.

- `window::window_model_agent_test::window_agent_bookmark_test::subdivision_test::row_wire::native_openai_n007_delete_third_title_xml` 종료 0. HWPX 세 번째 제목 행 삭제 3→2의 실제 메뉴 승인, 저장 재열기, Undo/Redo를 통과했다. 첫 본문과 점유된 세 번째 제목 행은 합성 루프백 전 거절됐고 취소 대조도 통과했다.
- `window::window_footnote_test::g099_inherited_header_restores_only_on_saved_page_in_both_formats` 종료 101. 첫 HWP 검사에서 상속 owner 및 본문 단언을 지난 뒤 `window_footnote_test.rs:1150:64`의 `inspector.caret_rect`가 `Unsupported`였다. 호출은 세 위치를 순서대로 검사하지만 최초 원시에 실패 위치가 구체적으로 기록되지 않았다. 모달, HWPX 진행 및 콜드 재시작 자식은 미도달이다. 최초 stderr SHA-256 `4713c05c96f0bbd31b15a5dae9b94b1d8cab4728a382e4817914296bafb08092`.

개별 등록·실행·stdout/stderr SHA-256을 담은 앱 `results.json` SHA-256 `6b1e4c1d3ae309ae3c2dae1abbec2e7dff998b9af97901c6b5ae9e0522c095f1`. 앱 원시는 `build/nr26/batch116-app`.

## A021 최종 HWPX writer 입력

정규 259의 분리 overlay 엔진·래퍼를 새로 컴파일했다. 봉인 EXE SHA-256 `24fd6e110b37e3607234b481f91158de8d0bd623ea49b9f0be521e4e121815c8`. `rhwp::header_footer::tests::a021_final_hwpx_writer_input_preserves_blank_story_delta` 1건 종료 0. 같은 EXE의 ZIP proof, 생성 ID 부정 대조, authority wrapper도 각각 1건 종료 0이었다.

빈 머리말 및 꼬리말 양쪽에서 source format/topology/authority, 기대 live/final sections, 인증된 source vpos, live 및 final row/offset, final resource payload scope, final origin/context, 역변환한 원래 context/authority, current 또는 completed projection 부재가 모두 참이었다. 무편집 대비 편집 live writer 입력과 rollback의 페이지 수·run·bounds·baseline·비텍스트 필드 및 strict layout이 각각 일치했다. 이 진단은 writer에 들어가는 모델에 한정되며 제품 writer 방출 정책을 수정하지 않았다. 원시 `build/nr26/batch116-a021`, 결과 SHA-256 `bb6f0647bedcc9367d29c59b83d4144d37222df8905d90e9f08783161c4d04e3`.

## G132 native spacing gate

해당 259 overlay의 새 rhwp rlib SHA-256 `6bc6e80b805bee29df6cf5ae0ebec27fe99068cf603caa5a24d3fb99e0f46535`와 같은 Cargo 기록의 serde_json SHA-256 `c3b4763862567f186a035214aa7630d6c6d454c9f9327d502bd6bd4ae064b21f`를 직접 링크했다. 114/115차 동일 probe, B93 두 시료와 환경 플래그를 재사용했다. 빌드·링크·실행 각각 종료 0. 봉인 EXE SHA-256 `49de0e8ce9f89a4e375257727b30f3dc8dd4669afe27ca54cf1f89f8870faa86`.

기본/부모 캡션 × 병합/분할 네 조합에서 live와 prepared 각각 owner 0/2에 대한 `rejected_nonzero_slot=true`가 두 번씩 관측됐다. 현 소스상 그 호출은 stored-pagination과 native-HWP5 조건을 통과한 편집 세션의 경로에 있다. 이후 `composer stored=false`에서 8 DIP를 더했다. sealed는 `session_edited=false`·`composer stored=true`로 4 DIP를 더했고, nonzero-slot 검사 표식은 없었다. sealed의 native-HWP5 플래그는 별도로 출력하지 않았다. 후행 두 표식은 −4 DIP, 선행 두 표식은 0 DIP였다. 두 시료 SHA-256은 전후 일치했다. 관측은 이 네 형식 조합의 해당 분기에 한정되며 guard는 변경하지 않았다. stderr SHA-256 `84c9ff3a650d576545f6e855c519a0db46298c41670117d207cbf5217d3c0d78`, 원시 `build/nr26/batch116-g132`.

앱의 일반·격리 dependency graph 조회는 각각 종료 0이었고 양쪽 모두 동일 동결 경로의 rhwp/rhwp-wrap을 가리켰다. 실행 대상은 위 격리 앱 EXE다.

중앙 작업트리에서 G132 원시·봉인 실행 파일을 `build/nr26/preserved-batch116-g132`, G099 최초 실패 로그를 `build/nr26/preserved-batch116-g099`에 보관했다. N007의 적용 범위는 [별도 기록](nr-12-n007-native-scope.md#116차-hwpx-제목-3행의-마지막-제목행-삭제), A021의 최종 입력은 [별도 기록](nr-26-batch116-a021-writer-input.md)에서 확인할 수 있다.
