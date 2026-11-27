# NR-26 85·86차 최초 합본 Windows 검수

**컴파일 차단, 지정 11건 미실행.** 제품 기준 `1d57000d03d2ebcfcdb72a361ca6c435a61a42d0`, 동결 소스 `07148a8ea01916c9727157fc502033fa7f3f61f3`, 트리 `c044ff378f1ae75a603b8407a8fb45afa486f5a0`. 공식 rhwp 257 `ccf528d99a449241`, Windows GNU release offline/locked/jobs 1. 80차 교정의 컴파일 캐시만 단일 슬롯에서 재사용했다.

| 전체 타입 구성 | 종료 | 최초 실패 |
| --- | ---: | --- |
| 격리·루프백 | 101 | `E0308`, `recovery_process_test.rs:1741`. N018 콜백이 `directory`를 캡처하므로 `on_worker_desktop`의 `fn()`과 맞지 않는다. |
| 일반 | 101 | `E0599` 두 건, `native_r10_context_boundary`가 포함한 `model_session.rs:265–266`. 모의 `HeaderFooterCreationReview` 및 `HeaderFooterDeletionReview`에 `workspace()`가 없다. |

링크와 등록 조회를 시작하지 않았다. A021/A022, G132, N018/N044 및 R05 관련 11개 모두 런타임 미도달이다. 보존 자료 646개의 전후 SHA-256이 일치했다.

원시 경로 `build/nr26/batch85`. 소스 아카이브 SHA-256 `0f5cd10f3ae5540fa926bfb286354ca87ee8b5ed86937777d8647010d4a7deda`, 격리 최초 타입 로그 `eaa6afbbfe64491ef6cc1e1a5af4c79c8b77748033761e66cabf95dccc225a3c`, 일반 최초 타입 로그 `00538aba6ae960b6b98ae8897de6b8fdb9cc68d2f358f597f986d728b474ebec`.

작업 저장소 `build/nr26/preserved-batch85-first-compile`에 최초 파일 17개를 지문 대조 후 보관했다. 후속은 기존 N018 환경 값을 시험 콜백 안에서 읽고, R10의 두 시험 대역에 제품과 같은 승인 업무 조회 계약을 추가해 재실행한다.
