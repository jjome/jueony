# NR-17 / NR-24 저장 버전 두 개 비교

기준은 로컬 main `ba3c61de`다. 제품 호출은 `document_history::compare_workspace_versions(&mut store, workspace, document_id, format, &before_id, &after_id)`다. 호출자는 같은 이력 목록에서 가져온 두 ID를 비교 순서대로 전달한다. 기존 `WorkspaceHistory::versions`에서 표시 이름과 날짜를 얻는다.

Git 저장소 경로, 문서·형식 접두사, 현재 ref와 캡처된 객체 일치는 기존 `read_version`이 확인한다. 바이트 형식은 기존 파일 검사와 문서 파서가 확인한다. 활성 업무와 상태 리비전을 확인하고, 결과를 반환하기 전에 다시 대조한다. 풀어 놓은 사본이나 Git 작업 트리를 만들지 않는다.

결과의 `scope()`, `version_id(side)`, `report()`는 원본과 표시 항목을 연결한다. `resolve_destination(side, selection)`은 그 비교에 사용한 메모리 스냅샷의 주소와 버전을 반환한다. 선택 UI에서 현재 편집기의 캐럿을 이동할 때 이 주소를 그대로 적용하면 안 된다. 양쪽 저장본 뷰를 표시하거나 이동을 제공하는 기능은 후속 Win32 범위다.

합성 표적은 HWP와 HWPX 각각에서 본문과 일반 2×2 표 셀의 변경, 양쪽 저장본의 주소, 업무·문서·형식 혼입 및 현재 ref와 일치하지 않는 ID의 거절을 확인한다. 비교 전후의 Git 저장소 파일과 현재 문서 파일을 대조하고, 현재 편집기의 Redo와 Undo가 계속 동작하는지 확인한다.

Windows Rust 1.93.1의 기존 오프라인 캐시를 썼다. `build/rhwp-wrap/nr24-git-version-compare/focused-stable.ps1`은 현재 제품 라이브러리를 빌드하고 저장소에 커밋한 테스트 파일을 포함하는 작은 실행 파일을 링크한다. 로그는 같은 디렉터리의 `focused-stable.log`다. 전체 Cargo 테스트와 Win32 앱 링크는 실행하지 않았다.

준비된 Windows 개발 환경에서 같은 테스트를 실행한다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --lib compares_two_git_versions_in_both_formats_without_editing_live_documents_or_history
```
