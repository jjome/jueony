# NR-18 업무 작업 루트 첫 저장 포트

기준 `a5accd68`. 업무 모델에 선택적 `work_root`를 추가했다. 기존 스키마 1에서 이 필드가 빠진 프로필을 그대로 연다. 다른 업무에 이미 배정된 동일 또는 상하위 루트는 거절한다. 참고 자료 연결 목록은 독립이며 기존 저장과 동작을 유지한다.

`WorkspaceStore::set_work_root`는 사용자가 선택한 로컬 디렉터리를 검증해 정규 경로와 Windows 볼륨·파일 ID를 기존 잠금·스냅샷 비교·원자 쓰기로 게시한다. `None`은 연결 해제다. `resolve_work_root_directory`와 `open_work_root_file`은 명시한 업무의 최신 저장과 루트 ID를 대조한 뒤 검증된 상대경로를 사용한다. 루트와 조상 디렉터리 핸들을 유지하고 reparse와 상대경로 탈출을 거절한다. 이동한 폴더는 따라가지 않으며 같은 경로에 다른 디렉터리가 들어오면 `IdentityChanged`로 거절한다. 디렉터리 조회와 기존 파일의 읽기 핸들만 제공한다. UI에 폴더 선택기, 새 문서 기본 저장 위치, 파일 쓰기·삭제를 연결하지 않았다.

격리 Windows GNU에서 현재 래퍼와 라이브러리 표적만 기존 오프라인 엔진 캐시에 직접 링크했다. `workspaces` 필터 25건이 통과했다. 신규 검사는 루트 필드가 없는 구형 스냅샷, 두 업무의 같은 상대 파일 이름과 다른 내용, 하위 디렉터리, 상하위 중첩 및 탈출 거절, 참고 자료 링크와의 분리, 새 프로세스의 재조회, 오래된 저장소와 원래 경로를 다른 파일 ID로 바꾼 경우를 검사했다. Win32 공유 위반 32, 루트 이동, 이동 후 재생성에도 업무 스냅샷과 두 원본의 바이트가 유지됐다. 실제 ACL 정책을 바꾸는 시험은 신규 포트에서 실행하지 않았다. 링크 시 가용 메모리는 3,109,298,176바이트였다.

~~~powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib workspaces -- --test-threads=1
~~~

실제 직접 실행 스크립트와 로그는 `build/rhwp-wrap/nr18-work-root-a5accd68`의 `wrapper.ps1`, `storage.ps1`, `storage.log`, `memory.log`에 있다. 정규 GUI와 설치본은 실행하지 않았다.

기존 설치 G063 표적은 작업 A에서 업무 B로 전환 시 UI가 저장 읽기/쓰기 실패를 표시했으며 업무 JSON 바이트와 활성 업무 A가 유지됐다고 기록했다. 당시 stderr가 비어 실제 실패 단계나 오류 5는 판별할 수 없었고, 업무 전환 후 붙여넣기는 미실행이었다. 이번 포트는 해당 설치 저장 실패 원인을 판정하지 않는다. [기존 설치 증거](nr-26-06b76286-installed-g063-workspace.md)

저장 로그 SHA-256: 4a22f40325890820bd0460d3264c0285cf81388cb1a8a3821a678905769aca63.
