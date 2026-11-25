# NR-26 f24cdfbd Windows 통합 타입 검사

제품 `f24cdfbd1840d21a309416bfc6b7248c60b31bc5`, 트리 `4bdac3982a471512e2d0a94ba2f06f5ab5f175cc`. 분리 아카이브의 커밋 ID와 SHA-256 `c30afab17100d6ba1b13e32fe0b4e06c02e2e647094fee800fb04c1b0856a528`를 대조했다. 고정 준비 엔진 `2d33cc40da36477e`, 256개 패치, 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`를 확인했다.

기존 작업 전용 캐시로 정확한 앱 매니페스트에 `cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --all-targets`를 실행했다. **종료 101, E0583 1건**. `native_r10_context_boundary`가 `#[path = "../src/agent_review.rs"]`로 앱 모듈을 가져오면서 `apps/editor-native/src/agent_review.rs:93`의 `pub(crate) mod paragraph_tabs;`를 `src/paragraph_tabs.rs`에서 찾았다. 파일은 고정 커밋의 `src/agent_review/paragraph_tabs.rs`에 있다. 인접 선언과 같이 `#[path = "agent_review/paragraph_tabs.rs"]`를 붙이면 이 경로 차이를 해소할 수 있다. 수정 및 수정판 재검사는 이번 범위 밖이다.

열린 문서의 폴더 이동, 외부 사본 반입, 왼쪽 참고 관리, A017 문단 탭 승인, 재저장 전 이력 복구가 들어 있는 정확한 소스로 검사했다. 전체 타깃 검사 실패로 통합 타입 통과를 기록하지 않았다. 링크·실행·설치도 미실행이다.

`build/task17/f24cdfbd/run-with-local-cache.ps1 -Mode check`로 재현한다. `check-507f63fa-7413-41cd-8e97-ba0f4ade741a`에 명령·결과 JSON과 원시 `output.log`를 보관했다. 로그 SHA-256 `5abad089f7c97284f24595c21411bc6b39d01279c98602ca93ea4c75ec730a78`. 제품 소스, 공용 main·진행표 및 원격은 변경하지 않았다.
