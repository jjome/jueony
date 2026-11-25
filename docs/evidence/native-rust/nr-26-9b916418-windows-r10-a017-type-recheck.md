# NR-26 9b916418 Windows R10·A017 타입 재검증

제품 `9b916418c9016c2d61f198753078b9ea7cf34c9b`, 트리 `3aa5208ea8add3654ed8410e62e68829c9553d84`. 분리 아카이브 SHA-256 `cb1118f60382c0a24fd0c412553bcf93145ed56317bd456864b7cc29a2a66121`과 커밋 ID를 대조했다. 준비 엔진 `2d33cc40da36477e`의 256개 패치 및 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`를 검증했다. 기존 오프라인 레지스트리·Cargo 출력 캐시를 재사용했다.

Windows GNU Rust/Cargo 1.93.1과 고정 스냅샷의 앱 매니페스트로 `cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu`를 순차 실행했다.

| 추가 인자 | 종료 | 원시 로그 SHA-256 |
| --- | --- | --- |
| `--all-targets` | 0 | d1459dba29f3fff93b711b3f1a1927991b2946954ffec2b77d126b1cfbe924d6 |
| `--test native_r10_context_boundary` | 0 | ccbb8721bd949117fa70af72c449816603734b8c150a21f5c0b273040565b28a |
| `--all-targets --features native-isolated-desktop-tests,model-loopback-tests` | 0 | 0367c882e625a5cc369f2afbe3466614aee7970fea8ff80cc1070fe24f19b249 |

R10 자체는 소스의 cfg로 격리 기능 구성에서 비활성화된다. 기본 구성에서 실제 R10 타깃의 타입 검사를 단독 확인했고, 앱 테스트 타깃은 두 구성에서 타입 검사를 통과했다. A017 승인 테스트는 Agent 컨트롤러의 독립 테스트 모듈에서 컴파일된다. E0583은 재현되지 않았고 컴파일러 경고는 남았다. 이전 f24cdfbd 실패 로그의 SHA-256 `5abad089f7c97284f24595c21411bc6b39d01279c98602ca93ea4c75ec730a78`은 그대로였다. [이전 실패](nr-26-f24cdfbd-windows-integration-type-check.md)

`build/task17/9b916418/run-with-local-cache.ps1`의 `check`, `check-r10`, `check-isolated`를 실행했다. 원시 로그는 각각 `check-60b848fa-80bb-4aeb-a526-e64ffa1150de`, `check-r10-2bfdcc3f-fc32-4df3-995a-06752d038f9e`, `check-isolated-68b43398-1873-4fb6-b856-fe404e2704e0`의 `output.log`이며 명령·결과 JSON을 함께 보관했다. 링크·실행·설치는 미실행이며 제품 소스와 공유 main·진행표·원격은 변경하지 않았다.
