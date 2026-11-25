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

## 업무 관리 화면 연결

업무 및 채팅 창의 **작업 폴더** 버튼은 현재 활성 업무의 별도 소유 모달을 연다. 모달은 저장된 경로를 읽기 전용으로 표시하고 선택·해제를 제공한다. 선택은 기존 Win32 Shell 폴더 선택기를 작업 폴더 전용 제목으로 연다. 취소 시 저장 기록을 변경하지 않는다. 해제는 확인 뒤 루트 바인딩만 제거한다. 다른 업무의 루트와 겹치거나 저장에 실패하면 현재 표시와 원본을 보존하고 상태줄에 이유를 보여 준다. 기존 연결 폴더 목록, 분할과 공용 Window는 수정하지 않았다.

Windows GNU의 인증된 로컬 캐시로 `workspace_dialog.rs`, `folder_picker.rs`, `file_dialog.rs`만 편집기 라이브러리에 연결한 격리 하니스를 만들었다. `work_root_modal_selects_displays_and_detaches_real_folder`는 실제 소유 Shell 선택기에서 취소, 한글 경로 선택, 다른 업무 경로 거절을 실행했다. 해제 확인 결과는 하니스에서 취소·승인을 주입했고, 저장소 재개방에서 활성 업무의 해제와 이웃 업무 루트·외부 연결·합성 원본 보존을 확인했다. 같은 바이너리에서 업무 관리 표적 6건 통과, 기존 대화형 2건은 제외됐다. 첫 작은 하니스는 테스트용 파일 대화상자의 모듈 경로가 어긋나 수정 후 재사용했다. 정규 앱·설치본 및 물리 입력은 미실행이다. 로그와 명령은 `build/rhwp-wrap/nr18-work-root-dialog`의 `test-reuse.ps1`, `test-reuse.log`, `regression.log`에 있다.

저장 위치 후속은 활성 업무 ID와 최신 프로필 스냅샷을 확인한 다음 `WorkspaceStore::resolve_work_root_directory`에 `FolderRelativePath::root()` 또는 검증된 하위 폴더를 넘기는 지점에서 연결한다. 반환 `ResolvedWorkspaceDirectory`는 검사한 경로와 조상 핸들을 유지한다. `open_work_root_file`은 기존 상대 파일의 읽기 전용 핸들이다. 이 변경은 새 이름 저장의 초기 폴더나 쓰기 대상을 바꾸지 않는다.

## 새 문서 첫 저장 위치 포트

기준 `e89427a8`. `file_dialog::save_first_workspace_document(owner, format, workspace_profile, write)`는 일반 첫 저장용이다. 호출자는 기존에 확인한 폐기/사용자 프로필 경로의 선택적 Workspaces 디렉터리를 전달한다. 프로필이 없거나 활성 업무에 루트가 없으면 기존 `save_new_document`를 사용한다. 루트가 있으면 검증된 현재 루트를 Win32 Shell의 시작 폴더로 지정한다. 사용자가 직접 선택한 다른 목적지는 기존 경로·확장자·기존 파일 거절 규칙으로 검증한다.

확인 뒤 `WorkspaceStore::guard_workspace_activation`으로 당시 업무·스냅샷 리비전을 쓰기 잠금 아래 대조한다. 루트의 정규 경로와 파일 ID를 다시 검사하고 디렉터리 핸들과 업무 잠금을 `write`가 끝날 때까지 유지한다. 업무 또는 루트 변경, 루트 이동·같은 경로의 재생성, 그 사이 업무 스냅샷의 다른 변경은 저장을 중단한다. 대화상자를 띄운 동안에는 이 잠금을 잡지 않는다. 해석한 루트는 초기 제안이므로 사용자가 명시한 외부 목적지를 금지하지 않는다.

01 연동은 `WindowState::save_file`의 `session.save_dialog_format(new_path)`가 형식을 돌려주는 지점이다. 일반 저장(`new_path == false`)이고 대상이 새 미바인딩 문서일 때 이 포트를 호출하고, `write` 안에서 캡처한 탭/문서 리비전을 재확인한 뒤 `session.save(Some(path))`를 호출한다. 경로만 콜백에서 꺼내 바깥에서 저장하면 보호 핸들이 먼저 풀린다. 명시적 다른 이름 저장과 기존 파일 저장, 가져오기·내보내기 및 복구 진입점에는 기존 경로를 유지한다. 공용 `window.rs` 연결은 이 후보의 범위 밖이다.

격리 Windows GNU 실제 Shell 표적에서 두 업무의 HWP/HWPX 시작 폴더와 기본 확장자, 취소 시 콜백 미호출, 선택 후 생성 및 편집기로 바이트 재열기를 확인했다. 별도 가드 검사에서 업무 전환과 루트 이동·교체 뒤 콜백 미호출을 확인했다. 일반 파일 대화상자 회귀까지 5건 통과, 대화형 기존 표적 1건 제외. 처음에는 Shell이 정규화된 verbatim 경로를 거절해, 검증된 루트의 Shell 입력 표기만 드라이브 형식으로 바꾼 뒤 통과했다. 저장 확인은 하니스의 기존 파일 덮어쓰기 없는 콜백으로 실행했다. 정규 앱 버튼과 설치본 저장은 미실행이다. `build/rhwp-wrap/nr18-first-save-e89427a8`의 `test-reuse.ps1`, `test-final.log`, `regression.log`가 실행 기록이다.
