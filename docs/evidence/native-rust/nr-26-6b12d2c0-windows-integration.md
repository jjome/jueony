# NR-26 6b12d2c0 Windows 통합 검수

제품 6b12d2c0910124d50f16a5328ecd55610e06bbc2, 트리 bea0456731ca2d249d1192fbfe7f51a2ce9e8686, 검사 소스 아카이브 SHA-256 0aff1f6aecb2a74750881bc7971c8c0468e8ca2585a18e85a7305fcbf789172e. Windows GNU Rust/Cargo 1.93.1, 오프라인 캐시와 준비 엔진 2d33cc40da36477e(256패치)를 재사용했다. 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539.

공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다. 아래 세 구성의 종료 코드는 모두 0이다.

| 구성 | 로그 SHA-256 |
| --- | --- |
| --all-targets | c9e46a020f5367dddcdaa2d966be024376f6b68b979f1747bdc7b3d8889072ec |
| --test native_r10_context_boundary | d7eb7b24f1af6284be01de766637402ac0483584ae504057e1b96d1f2fe1d123 |
| --all-targets --features native-isolated-desktop-tests,model-loopback-tests | e9f19eed18da4638cae88f96d72ee3adca41de887c04e43f5ded3b37cdb9316a |

R10의 테스트 전용 Preview가 SectionColumnsReview, PreparedRowHeight, PreparedCellPadding을 생성 불가 타입으로 선언함을 확인했다. 같은 고정 소스에서 래퍼, 편집기 라이브러리 및 두 시험 EXE를 직접 컴파일해 폐기 임시 프로필에서 --nocapture --test-threads=1로 실행했다. 처음 캐시 검증은 실제 명령에서 참조하지 않는 이전 래퍼의 지문 변경을 검출했다. 세 명령의 기록에서 미사용을 확인한 뒤 그 항목만 제외했고, 사용한 의존성은 컴파일 전후 지문을 대조했다.

| 실행 | 결과 | EXE SHA-256 | 로그 SHA-256 |
| --- | --- | --- | --- |
| native_r10_context_boundary | 68 통과, 실패·무시 0, 종료 0 | 7a21b564df7ae42768aea4bd1e45b2544d5f926fbe7c469be41c509de33f1221 | 0cfd6e58f5ce665bedfc4c89aa63bd5e1e552632ed5df80e4a4f5f7267967e4a |
| manual_macro_model | 1 통과, 실패·무시 0, 종료 0 | 895b98c3d6d7a358d7455a46a29a813ea6d8548b477fe01b7fb0e7529922aec0 | 3752094eb8998b7d35d98c71c2dd5427a15234dc7dd24df6ad879b3696e4d2dd |

R10 실행에는 A034 양형식 용지 재열기·낡은 원본 거절, A033 행 높이·셀 안 여백 승인, 기본 번호·글머리표 승인이 포함됐다. N039는 두 형식의 마스킹된 계획과 로컬 승인 후 매크로 적용을 별도 시험했다. 합성 응답과 주입된 전송 포트만 사용했다. 메뉴 ID 253개가 모두 고유했고, 1691 용지, 1683 번호, 1682 글머리표, 1684 저장된 목록 적용·해제, 1812 행 높이, 1813 셀 안 여백의 등록 및 디스패치를 정적으로 확인했다. 메뉴 로그 SHA-256 d4c776bcd7538568ed5d58f56339e7f6a6fc0c91bb2e1ad5592745ea90dbb93f.

원시 기록은 build/task17/6b12d2c0의 check-*/command.json, output.log, result.json 및 r10-run-fresh에 있다. check-menu.ps1, run-with-local-cache.ps1, build-r10.ps1로 재현한다. 후속 A048과 A006 통합 검수, 정규 제품 링크·설치, 실제 Win32 메뉴 승인, 한글 2024, 실제 계정·장치 검증은 미실행이다.
