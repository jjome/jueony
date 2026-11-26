# NR-26 열한 번째 Windows 통합 검수

기준 259ef2f7541fe234c62f11ef258a82c0c80e91af에 0c4e5b7bf6e3115a451b8829a613134162d2b427 한 건만 적용했다. 테스트 응답 코드와 그 근거 문서가 변경됐다. 나머지 apps 및 engine의 Git 소스와 메뉴/디스패치, 잠금 파일은 바이트 수준에서 같다. 후보 a6e078e42f6085849452b5e127ffa726c78083e6, 트리 95da491b53ae636b40b20641696d7c752f95f1c5, 전체 추적 소스 아카이브 SHA-256 7d5d5a6f9c2a9a9bc9f194a604ed2d2e239b7cd8823545a6b0129360d1f9173f.

Windows GNU Rust/Cargo 1.93.1. 준비 엔진 2d33cc40da36477e 256개 패치의 SHA를 후보에 대조했다. 준비 매니페스트 2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 첫 배치 7641811bb의 자체 오프라인 레지스트리와 타입 캐시를 재사용했다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 일반 앱 타입 검사 | 종료 0 | 992926ce9cfd8ee0a588c2215a159bc813501fc04edd606a32678ff0b4fa2d82 |
| 격리 Win32·루프백 타입 검사 | 종료 0 | c0ae38dfdc16219e8164c47739cb3034ddb22b4f080dedca66e499479310d86c |
| 정적 메뉴 ID | 293개 고유, 1031·1819·1849·1850·1851 등록과 디스패치 일치 | 98b282318c69a44b0c3ccbd9c90076b8ab5533b82a46f2dd35ca66ad89b9dcef |

타입 검사는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --bin jueony-editor-native에 일반 또는 --tests --features native-isolated-desktop-tests,model-loopback-tests를 적용했다. 격리 앱 단일 링크를 준비했다. 공통 소스 파일 목록 SHA-256 1a0011577e9f025e580a848eecd1cad02ffe1e614de8fa79627e7397651945e9.

## 고정 후보 HWND

| 표적 | 결과 | stdout SHA-256 | stderr SHA-256 |
| --- | --- | --- | --- |
| native_protected_open_menu_hwp | PASS | f173ceaa25a6b05ba224f34340baed65dd55c0b56515360bb9b68c4a76a83f61 | 859ccef784f10ec7acf277f9a87c5335040974442a033f848d448c1680377c10 |
| native_protected_open_menu_hwpx | PASS | c993faa4053993709e40746e5226eba345a79ac9dcfc1b23866f34e289af098c | 859ccef784f10ec7acf277f9a87c5335040974442a033f848d448c1680377c10 |
| native_password_copy_menu_hwp | PASS | 8431db7ce1dffcd1ddb38f9065adf1c8b7732b79563b4a529ca00ec2988154fd | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_password_copy_menu_hwpx | PASS | 99eb0d690cbc9ada20bb263e20a7eaa40fac9b397ea6b564c81b2e63b227ff58 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| native_document_tabs_isolate_document_state | PASS | 52d1d3c31db49151a800ddf0f2645050dae304d51ff6c721876d0e415fc0aff1 | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

합계 5 통과, 0 실패, 0 미실행. 시험 EXE SHA-256 e367e4b3588f1c49bfd4c37ad7247632670e2a254a8a42c2faa4cf92f4f362b1, 재사용 입력 목록 SHA-256 95f6217cc4f4298de3a3a7346c5543d562eedf228d3835863b79ed36ffa9c214. 메모리·경쟁 프로세스 게이트 로그 SHA-256 1ab8dc256409e5300878ce7ca9810839c454ba993463e95558b49b35afddf9b0. 원시 소스·명령·로그는 전용 작업트리 build/nr26/a6e078e42에 있다. 사용자 프로필, 실제 IME, 정규 설치, 외부 전송·실계정·물리 장치는 이 범위 밖이다.

가용 물리 4.19GiB, 커밋 여유 30.36GiB, 경쟁 컴파일러가 없는 상태에서 기존 opt0/debuginfo0/단일 링커 스레드 명령으로 앱 시험 EXE만 링크했다. 기존 래퍼 rlib SHA-256 2f81eb31dcc354f3ec2dfa71971007af04141186b46a94d40fd0dac29266bb54와 앱 rlib SHA-256 2ce128ca0f3b15662acb64ae94cc7c3cd68ba889353f35d033670ae357420259를 연결 직전 대조했다. 제품 구현은 다시 컴파일하거나 변경하지 않았다.

HWP와 HWPX 보호 Open을 각각 전용 데스크톱의 정확한 한 개 표적으로 실행해 종료 0을 확인했다. 암호 취소와 오입력 오류 응답, 올바른 암호의 읽기 전용 메타데이터, 동일 바이트 파일 교체 거절, 활성 탭·dirty 편집·복구본과 원본 보존에 도달했다. 마지막 동일 경로 재선택에서는 저장 확인을 승인해 dirty 문서가 저장됐고, 그 전에 선택한 파일의 신원은 변경된 것으로 거절됐다. 사본 양형식과 문서 탭 격리도 통과했다. 보호 모달 원시 로그는 단계와 조건 일치 여부만 기록하며 비밀이나 경로 원문을 포함하지 않는다.
