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

기준 `e89427a8`. `file_dialog::save_first_workspace_document(owner, format, workspace_profile, write)`는 일반 첫 저장용이다. 호출자는 기존에 확인한 폐기/사용자 프로필 경로의 선택적 Workspaces 디렉터리를 전달한다. 프로필이 없거나 활성 업무에 루트가 없으면 기존 `save_new_document`를 사용한다. 루트가 있으면 검증된 현재 루트를 Win32 Shell의 시작 폴더로 지정한다. 선택한 목적지는 기존 경로·확장자·기존 파일 거절 규칙과 아래의 업무 루트 경계를 모두 통과해야 한다.

확인 뒤 `WorkspaceStore::guard_workspace_activation`으로 당시 업무·스냅샷 리비전을 쓰기 잠금 아래 대조한다. 루트의 정규 경로와 파일 ID를 다시 검사하고 디렉터리 핸들과 업무 잠금을 `write`가 끝날 때까지 유지한다. 업무 또는 루트 변경, 루트 이동·같은 경로의 재생성, 그 사이 업무 스냅샷의 다른 변경은 저장을 중단한다. 대화상자를 띄운 동안에는 이 잠금을 잡지 않는다. 루트를 사용하는 일반 첫 저장은 업무 루트와 하위 폴더에 한정한다.

01 연동은 `WindowState::save_file`의 `session.save_dialog_format(new_path)`가 형식을 돌려주는 지점이다. 일반 저장(`new_path == false`)이고 대상이 새 미바인딩 문서일 때 이 포트를 호출하고, `write` 안에서 캡처한 탭/문서 리비전을 재확인한 뒤 `session.save(Some(path))`를 호출한다. 경로만 콜백에서 꺼내 바깥에서 저장하면 보호 핸들이 먼저 풀린다. 명시적 다른 이름 저장과 기존 파일 저장, 가져오기·내보내기 및 복구 진입점에는 기존 경로를 유지한다. 공용 `window.rs` 연결은 이 후보의 범위 밖이다.

격리 Windows GNU 실제 Shell 표적에서 두 업무의 HWP/HWPX 시작 폴더와 기본 확장자, 취소 시 콜백 미호출, 선택 후 생성 및 편집기로 바이트 재열기를 확인했다. 별도 가드 검사에서 업무 전환과 루트 이동·교체 뒤 콜백 미호출을 확인했다. 일반 파일 대화상자 회귀까지 5건 통과, 대화형 기존 표적 1건 제외. 처음에는 Shell이 정규화된 verbatim 경로를 거절해, 검증된 루트의 Shell 입력 표기만 드라이브 형식으로 바꾼 뒤 통과했다. 저장 확인은 하니스의 기존 파일 덮어쓰기 없는 콜백으로 실행했다. 정규 앱 버튼과 설치본 저장은 미실행이다. `build/rhwp-wrap/nr18-first-save-e89427a8`의 `test-reuse.ps1`, `test-final.log`, `regression.log`가 실행 기록이다.

## 첫 저장 대상의 폴더 경계

`write_checked`는 저장소 활성 가드를 얻은 뒤 `resolve_work_root_save_parent`로 Shell이 선택한 절대 부모 경로를 연다. 원래 경로의 모든 구성 요소를 재분석 지점을 따라가지 않는 핸들로 검사하고, 루트 파일 ID를 다시 확인한 다음 두 정규 경로를 경로 구성 요소 단위로 대조한다. 실제 루트 또는 하위 폴더만 통과한다. 검증된 부모의 정규 경로와 안전한 파일 이름으로 대상 경로를 다시 구성하고 기존 파일 여부를 검사한다. 대상 부모와 조상 핸들은 쓰기 콜백이 끝날 때까지 유지된다. 이미 이동해 선택 경로에서 사라진 폴더는 열기에 실패한다. 검증한 뒤에는 열린 핸들이 콜백 중 폴더 이동을 막는다. 명시적인 다른 이름 저장과 루트 없는 경우의 경로는 기존 함수를 사용한다.

격리 Windows 하니스 `build/rhwp-wrap/nr18-first-save-contained`에서 파일 대화상자 표적 6건 통과, 기존 대화형 1건 제외. 실제 같은 접두 이름의 외부 폴더, 루트 아래 외부를 가리키는 NTFS junction, 이동 전 하위 경로는 쓰기 콜백에 진입하지 않았다. 적격 하위 폴더의 이동은 콜백 안에서 거절됐고 해제 후 정상 이동했으며, 두 형식의 실제 Shell 저장·재열기는 이전과 같이 통과했다. 하니스는 합성 파일을 생성하는 콜백을 사용했다. 실제 편집기 파일 쓰기 포트까지 확장한 별도 링크는 가용 물리 메모리 2GiB 미만으로 보류했다. 공용 Window와 정규 설치본은 미실행이다. 실행 명령은 `test.ps1`, 최종 회귀는 `regression.log`에 있다.

## 왼쪽 작업 문서 트리 목록 포트

기준 `532b532c`. `WorkspaceStore::list_work_root(workspace, relative)`는 업무 ID와 `FolderRelativePath::root()` 또는 펼칠 상대 폴더를 받는다. 최신 업무 스냅샷에 연결된 루트의 ID를 확인하고 해당 폴더의 핸들과 조상을 유지한 채 바로 아래 디렉터리 및 확장자가 HWP/HWPX인 일반 파일을 반환한다. 확장자는 대소문자를 구분하지 않으며 목록에서 문서를 열거나 구문을 검사하지 않는다. 폴더 우선, 같은 종류에서는 기존 상대경로 순서를 유지한다. 참고 자료의 `list_folder`와 연결 모델은 별도로 유지하되 `CheckedDirectory`의 기존 4,096개 열거 상한, 경로 한도, reparse 검사만 공유한다. 지원하지 않는 확장자는 목록에서 제외하고 reparse 등 안전 검사를 통과하지 못한 항목은 `skipped`에 포함한다.

기존 Windows GNU 오프라인 의존성으로 단일 `workspaces` 표적을 링크하고 합성 자료만 실행했다. 27건 통과. 신규 회귀는 두 업무의 한글 하위 폴더, HWP/HWPX 대소문자, PDF의 참고 자료 목록 유지, 실제 NTFS junction의 숨김/직접 진입 거절, 루트 이동·같은 경로 교체·명시 해제, 이웃 업무 목록과 원본 바이트 보존을 확인했다. `build/rhwp-wrap/nr18-work-root-list-532b532c`의 `storage.ps1`, `storage.log`에 실행 기록이 있다. 공용 트리 연결과 정규 앱·설치본은 실행하지 않았다.

## 왼쪽 Win32 작업 문서 트리 컨트롤

기준 `9e4f3203`. 독립 `WorkDocumentTree`는 Win32 TreeView를 생성하고 실제 루트 디렉터리 이름을 표시한다. 펼치기 때만 `WorkspaceStore::list_work_root`를 호출해 하위 폴더와 HWP/HWPX를 추가한다. 문서 선택에서는 검증된 읽기 핸들로 파일 ID를 캡처한다. Enter 또는 현재 선택 항목 위의 더블클릭은 활성 업무·스냅샷과 파일 ID를 다시 확인한다. 업무 변경·루트 끊김·선택 뒤의 파일 교체는 열기 이벤트를 반환하지 않는다. 이벤트가 제공하는 열기 핸들은 부모 디렉터리를 잡고 있으므로 콜백에서 동기적으로 처리한다.

01 연동은 `WorkDocumentTree::create(parent, id)`로 생성하고 `layout(x, y, width, height)`로 배치한다. 업무 전환, 작업 루트 설정·해제 및 명시 새로 고침 완료 뒤 최신 저장소로 `reload(&store)`를 호출한다. 프로필이 없어졌으면 컨트롤을 버린다. 소유자가 자신의 `WM_NOTIFY`에서 `notify(header, &fresh_store)`를 호출한다. `Selected(Some(relative))`는 문서 선택이고 `Selected(None)`은 폴더 또는 선택 해제다. `Open(OpenedWorkspaceFile)`은 검증된 읽기 핸들과 경로이며, 기존 문서 열기 흐름은 이 이벤트에서 호출한다. 열기 전에 이벤트를 지연시키거나 핸들을 먼저 버리면 다시 검증해야 한다. 펼치기 오류는 상태를 표시하고 Win32 알림 결과에 1을 반환한다. `window.rs` 및 `window_chat_pane.rs`는 변경하지 않았다. `main.rs`에는 독립 모듈 등록만 추가했다.

격리 Windows GNU에서 전용 TreeView 하니스 1건 통과. 소유 HWND가 실제 알림을 받아 한글 루트·하위 폴더 펼치기, HWP/HWPX 선택 후 Enter 열기 콜백, 같은 경로의 파일 교체, 업무 전환, 루트 이동 후의 활성화 거절과 목록 비우기를 확인했다. 선택 파일은 읽기 콜백을 검증하는 합성 바이트다. 형식 파싱, 물리 마우스 더블클릭, 공용 패널과 실제 열기·편집 연결은 미검증이다. 첫 하니스에서 이전 래퍼가 기준 앱의 새 표 페이지 나누기 심볼을 제공하지 않아, 기준과 동일한 래퍼 소스의 기존 아티팩트로 교체했다. 전체 앱 링크는 실행하지 않았다. `build/rhwp-wrap/nr18-work-tree-9e4f3203/test.ps1` 및 `test-final.log`에 실제 실행 기록이 있다.

## 작업 문서 트리와 수정 금지 연동

기준 `38e29cd18463488cf463bcd682ee602237bcfb29`. 적용 순서는 좌측 패널 `23d5b631`, TreeView `844686c4`, 생성·배치·갱신·열기 `d824fd87`, Window WM_NOTIFY 배선 `9850c263`, 보호 회귀 `761ef3e3`이다. 트리는 다시 검증한 업무와 파일 핸들을 유지한 채 `open_document_path`로 넘긴다. `DocumentFileSession::open` → `Preview::open_file`의 기존 파일 바인딩이 업무 루트의 수정 금지를 적용한다.

Rust 1.93.1 Windows GNU에서 오프라인 기존 의존성으로 편집기 테스트 대상 메타데이터 검사와 단일 테스트 바이너리 링크를 완료했다. 링크 진입 가용 물리 메모리는 3,404,595,200바이트였다. 샌드박스 실행은 별도 테스트 데스크톱 생성에서 Win32 5가 났다. 같은 바이너리를 별도 데스크톱 생성이 허용된 환경에서 다시 실행해 표적 1건이 통과했다. 업무별로 다른 보호 하위 폴더에서 실제 합성 HWP/HWPX를 TreeView Enter로 열고, Win32 문자 입력 뒤 경고 및 본문·리비전·dirty·원본 바이트 유지와 업무 전환 직후 이전 항목의 열기 거절을 확인했다. 정규 설치본과 전체 회귀는 실행하지 않았다.

`build/rhwp-wrap/nr18-work-tree-lock-38e29cd1`의 `check.ps1`, `test.ps1`, `typecheck.log`, `hwnd-isolated.log`, `memory.log`를 사용했다. 기존 바이너리로 재현할 때 `TEMP`와 `TMP`를 해당 폴더의 `profiles`에 설정하고 별도 테스트 데스크톱을 만들 수 있는 셸에서 다음 표적만 실행한다.

```powershell
& "$out/window.exe" --exact window::window_chat_pane::work_tree::tests::workspace_work_tree_opens_protected_hwp_hwpx_and_rejects_old_rows --nocapture --test-threads=1
```
