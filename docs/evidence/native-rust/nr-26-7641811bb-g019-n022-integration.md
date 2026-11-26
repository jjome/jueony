# NR-26 첫 통합 배치 Windows 검수

기준 6ba95072b61ae215c876bc6f7b333933e1377361에 e51980bc0, ef6937267, 262a95544, 8a51c884a를 요청 순서로 충돌 없이 적용했다. 고정 후보 7641811bbdb2683cde165f53828e5b92f16ed533, 트리 7c39ee01511da8a9f18a3eed23c0cef4d282ad67, 전체 Git 아카이브 SHA-256 034534d5f9ca3e7005713c3b067fc10cf3f9f655818cf53ee6e526f8965fd326다.

Windows GNU Rust/Cargo 1.93.1, 잠긴 오프라인 의존성, 준비 엔진 2d33cc40da36477e의 256개 패치 SHA를 후보에 대조했다. 준비 매니페스트 SHA-256 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, 앱 Cargo.lock SHA-256 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 최초 레지스트리 복제본의 gix-pack 누락은 registry-miss에 보존했고, 기존 릴리스 캐시를 전용 경로에 복제해 오프라인으로 재검사했다.

| 타입 구성 | 종료 | 로그 SHA-256 |
| --- | ---: | --- |
| 기본 앱 | 0 | 9a5e77c7d146020e64245fe2f30a13d02e2e11415c7159a05a4c879f489b679d |
| 격리 Win32 + 루프백 테스트 | 0 | 790cbc30323b83520cfac5b747714a7ae696be8f78aeba038522e3e99480aa3e |

공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native다. 격리에는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 추가했다.

후보의 window_paragraph_measure.rs에서 ParagraphMeasure와 measure_shortcut을 변형 없이 추출했다. 실제 키 상태 대신 합성 상태를 연결한 Rust 시험 2개가 통과했다. Ctrl+F7이 양쪽 +200, Ctrl+F8이 양쪽 -200을 반환하며 반복 입력은 400→600→800→600이다. Ctrl+Alt의 오른쪽 전용 경로와 Ctrl 없는 입력, Ctrl+Shift+F7 및 key-up 제외도 확인했다. 하니스 소스 SHA-256 358b2e06bceb98ca1959bf660360dc63d8d71fb114c761fcba9f0906bf5a8d83, EXE SHA-256 5cbecf710635841767fac5e403a88e4004f408553fe8cf56bbb7038b483b2685, 실행 로그 SHA-256 ff55cf346d1209f6d7c6c0851861b85ad59e79a96d6a1ca244086a37d3128507.

G019 TSF 탭 전환과 N022 적용 포트의 결합은 타입 범위까지 확인했다. 대형 앱 빌드는 대기 중 메모리·비경합 동시 조건(3.8GiB 이상)을 충족하지 않아 시작하지 않았다. G019·G020·G021·N022의 실제 HWND, G086 루프백, 복구 표적은 모두 NOT_RUN이다. 소형 하니스는 메뉴 표시, HWND 키 라우팅, 실제 IME, HWP/HWPX 저장·재열기를 검증하지 않는다. 합성 입력만 사용했고 실제 프로필·설치·외부 전송은 없었다.

원시 명령, 아카이브, 엔진·소스 지문과 로그는 이 작업트리의 build/nr26/7641811bb에 있다. 마지막 링크 대기 로그 SHA-256 ed05e321d619057e3ae60c19e243ca28429e72cae7f9abdcc949f8c2c40475eb.
