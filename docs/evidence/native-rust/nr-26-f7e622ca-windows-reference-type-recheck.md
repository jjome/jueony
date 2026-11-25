# NR-26 f7e622ca Windows 참고 자료 타입 재검증

제품 f7e622ca0bb59fe6e35622c56a4c5184d2efed4b, 트리 adeefb0a5c65c2309d7c12879fb374b143007ece. 분리 아카이브 SHA-256 4ba4f05e120e5c2675e84d44873ed4280c50a1e42a59eb7ef9f763de6c62c5aa. 준비 엔진 2d33cc40da36477e, 패치 256개, 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539을 대조했다.

Windows GNU Rust/Cargo 1.93.1과 기존 전용 오프라인 캐시에서 고정 앱 매니페스트를 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu로 순차 검사했다. 아래 세 검사 모두 종료 코드 0이었다.

| 추가 인자 | 원시 로그 SHA-256 |
| --- | --- |
| --all-targets | 2eecde5e75ebaf0f2c0c224a36127be250a533718bccd79fdc593ac46b22c34e |
| --test native_r10_context_boundary | 80cedca216423f9451aa124ab8b3b9600667e2dc58505f75bf21ea53b405a18f |
| --all-targets --features native-isolated-desktop-tests,model-loopback-tests | 59ce33c39a3df6a9a086b558d55bfcaa8b1ee46d1aceb1a9b6fa1d82535646ea |

d8e26bc6의 PDF 하니스 E0432·E0282는 재현되지 않았다. 기본 R10 단독 검사는 HWP/HWPX 인용 승인 코드가 실제 활성화되는 모의 구성이다. 앞선 기본·격리 실패 로그의 지문은 그대로였다. 컴파일러 경고가 남았다. 테스트 실행, 앱 링크·설치는 미실행이다. [이전 실패 근거](nr-26-d8e26bc6-windows-reference-type-check.md)

build/task17/f7e622ca/run-with-local-cache.ps1의 check, check-r10, check-isolated로 재현한다. 원시 출력과 명령·결과 JSON은 각각 check-3ea4dd2b-48fa-43de-816a-1803093c2ce0, check-r10-405a5bd3-b162-47fa-a625-58568bca7fad, check-isolated-12ef5445-fdb2-43f5-9c7c-cf8a6e57c871에 있다. 제품 소스와 공용 main·진행표·원격은 수정하지 않았다.
