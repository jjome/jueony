# N016 최초 기록 게시의 작업트리 대조

근거 기준 `39f032e1e2eb5ade0d13559e05ec689a6fefd804`. 설치 제품 `5583959d36f2cd6f9d95b509210d962016ca5e5a`의 HWP·HWPX 워크스테이션 로그에서 최초 게시가 `PermissionDenied`, Win32 5로 실패했다. [설치 검증 기록](nr-26-5583959d-installed-docx-n016.md)

`save_scoped_selection`은 디렉터리 검사, 쓰기 잠금, 대상 스냅샷 대조 후 같은 디렉터리에 임시 파일을 만들고 쓰고 동기화한다. 대상이 없으면 `persist_noclobber`, 기존 대상이 있으면 `persist`를 호출한다. 설치 로그의 `Publish`는 두 호출 중 하나에서 난 오류에 한정된다. 기존 레코드가 없었던 첫 저장은 `persist_noclobber`였다. tempfile 3.27.0 Windows 코드는 임시 파일을 `FILE_ATTRIBUTE_NORMAL`로 바꾼 뒤 `MoveFileExW`를 플래그 0으로 호출한다. 두 단계 모두 Win32 5를 반환할 수 있으며 설치 로그에는 하위 API 구분이 없다.

작업트리 아래 새 합성 경로 한 곳의 대조 결과다. 일반 파일 및 NamedTempFile의 생성·쓰기·동기화, 열린 일반 파일의 `MoveFileExW(0)`, 신규 대상의 `persist_noclobber`, `keep`을 통한 임시 속성 정규화와 열린 파일의 `MoveFileExW(0)`가 성공했다. 기존 대상은 Win32 183 `AlreadyExists`를 반환했고 바이트가 유지됐다. 성공한 대상의 바이트도 대조했다. 종료 0, Win32 5 재현 없음.

이 결과는 쓰기 허용 작업트리에서 게시 동작이 성립함을 확인한다. 설치 폐기 Known Folder의 경로 또는 프로세스 권한 차이는 가능한 설명이며 원인으로 확정되지 않았다. 판별하려면 Win32 5가 난 동일 제품 프로세스 토큰과 동일 폐기 ViewPreferences 디렉터리에서 쓰기·동기화·속성 정규화·이름 변경을 각각 관측해야 한다. 이번 대조는 해당 디렉터리와 운영 프로필을 조사하지 않았고, OS·ACL·보호 속성·경로 설정 및 제품 소스를 변경하지 않았다.

재현은 전용 작업트리 아래 새 임시 Cargo 프로젝트(edition 2024, 의존성 `tempfile = "=3.27.0"`)에 [프로브](../../../scripts/native-verification/n016-publish-probe.rs)를 `src/main.rs`로 복사한다. 기존 Windows GNU 도구 및 레지스트리 캐시를 지정하고 `cargo generate-lockfile --offline`, `cargo build --offline --locked --jobs 1 --target x86_64-pc-windows-gnu`를 실행한다. 이 합성 프로젝트 디렉터리에서 바이너리를 실행하면 `publish-case`를 생성한다. 이미 생성된 경우 새 합성 프로젝트 디렉터리에서 실행한다.

원시 로그는 `build/n016-publish-probe/{lock,build,probe}.log`다. 독립 프로브만 빌드했으며 공용 릴리스 캐시는 사용하지 않았다.
