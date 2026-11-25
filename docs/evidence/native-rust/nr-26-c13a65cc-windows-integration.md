# NR-26 c13a65cc5 Windows 통합 검수

제품 c13a65cc5a08d46ed35f73114405cd134faf329b, 트리 e8613aea05039ab4bb9b63d4d9bd0e4ecf7baac1, 검사 소스 아카이브 SHA-256 038bd27a11fa710a44877f6a36c308fdab6282f3e96d7019eebb6ed87b931fef. Windows GNU Rust/Cargo 1.93.1, 단일 잡과 전용 오프라인 캐시, 준비 엔진 2d33cc40da36477e(256패치, 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539)를 사용했다.

공통 명령은 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다. 세 구성 모두 종료 0이다.

| 구성 | 로그 SHA-256 |
| --- | --- |
| --all-targets | 879917e2606b26adad4fd5fea2e0cd0e46c420f8f191aff8a63720b44bf8ea57 |
| --test native_r10_context_boundary | de8f0c601052cc510a0b62494e4bb0777300ce8c391f954d9a328bae8f8732a5 |
| --all-targets --features native-isolated-desktop-tests,model-loopback-tests | 62dc0022fdc81696d099355e3272807600f03c29d4d1cb55b35ee6fafd3845cb |

메뉴 열거형 ID 257개에 중복이 없으며 1693 A006 연속 제목행, 1692 A048 행 경계 표 분할, 1685 A029 본문 글자 서식, 1663 A001 초안, 1664 A002 삽입, 1814 A033 로컬 셀 굵기의 등록과 디스패치를 확인했다. 메뉴 로그 SHA-256 19877a0e01a8e6234a5cb762b02b8493a4a2a412e9406b4194870a7baa6ea91a. A048/A006, A001/A002/A003, A029/A033의 Win32 시험 모듈 등록을 대조했고 해당 기능 구성의 타입 검사에서 오류가 없었다. R10의 테스트 전용 Preview에는 A048에 필요한 생성 불가 TableRowSplitReview가 등록돼 있다.

현재 래퍼, 편집기 라이브러리, 두 시험 EXE를 이 스냅샷으로 직접 컴파일했다. 이전 검수의 지문 대조 스크립트로 실제 사용한 의존성을 확인하고 읽기 전용으로 재사용했다. 폐기 임시 프로필에서 각 EXE를 --nocapture --test-threads=1로 실행했다.

| 실행 | 결과 | EXE SHA-256 | 실행 로그 SHA-256 |
| --- | --- | --- | --- |
| native_r10_context_boundary | 68 통과, 실패·무시 0, 종료 0 | caad16ac48d480c3330446867c9fdade03efd109f4c87ee7e4b84a6decf45cb6 | 414f832a1280e6d57f6ff478d75e66fb8b87cf1f33b315af65aa9a69ad60bf45 |
| manual_simple_table_column | 2 통과, 실패·무시 0, 종료 0 | fe70a845c1d0d297f72a433809e2fe344c04d8d370d5e57601b9d2917f5ab28c | dc81d793531639e1e7013544eddc7dbc435de316a5f1c30104c316f33ae1295f |

R10에서 A006의 기존 반복 제목행 보호와 A002/A003의 로컬 합성 경계를 실행했다. N038 단독 시험으로 HWP/HWPX 삽입·빈 열 삭제와 비어 있지 않은 열의 거절, 기록 게시 실패 롤백과 Undo 보존을 확인했다. A006 신규 연속 제목행 지정과 A048의 실제 HWND 승인, A001 국소 흐름, 일반 한 줄 매크로 및 A029/A033의 실제 메뉴 승인은 실행하지 않았다. 정규 릴리스 링크·설치, 실제 공급자·한글 2024·물리 장치는 NOT_RUN이다.

build/task17/c13a65cc의 run-with-local-cache.ps1에 check, check-r10, check-isolated를 전달하며 각 check-* 아래 command.json, result.json, output.log가 있다. 같은 루트의 check-menu.ps1과 build-r10.ps1 및 r10-run-fresh에 나머지 검수 기록이 있다.
