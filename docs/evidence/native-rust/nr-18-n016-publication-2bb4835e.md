# NR-18/N016 셀 누름틀 선택 게시 진단

기준 `2bb4835e35dc967dd46975e2cc9a060a47b8b53a`. 읽기 창에 사용할 스냅샷 조회 오류와 모달 종료 후 선택 게시 오류를 `window_document_view.rs`에서 별도로 stderr에 남긴다. 공유 창과 메뉴의 상태·기존 모달 응답은 그대로 사용한다. 로그에는 `load` 또는 `save`, 실패 종류, I/O라면 OS 번호만 포함한다. 경로, 필드 내용, 선택 위치는 포함하지 않는다. GUI에서 stderr 수신기가 없는 경우 로그 수집은 보장되지 않는다. 선택 소유자나 지문이 달라 기존 가드가 저장소를 호출하지 않은 상황은 이 오류 경계의 범위 밖이다.

저장소의 `ViewPreferencesError::Publish`는 임시 파일의 최종 원자 게시 실패만 나타낸다. 경쟁·변경은 `Busy`·`Conflict`, 읽기 파싱 문제는 `CorruptSnapshot`·`UnsupportedSchema`, 나머지 준비 I/O는 `Io`로 분리된다. 기존과 같이 스냅샷을 대조하고, 같은 디렉터리에서 스테이징·flush한 후 `persist` 또는 `persist_noclobber`를 호출한다. 기존 파일 삭제나 비원자 쓰기 재시도는 추가하지 않았다.

전체 Windows Cargo 경로에서의 표적은 아래와 같다.

~~~powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib scoped_selection_publish_failure_preserves_existing_bytes -- --nocapture
~~~

실측은 Windows GNU Rust 1.93.1과 로컬 캐시의 serde/tempfile을 사용해 분리했다. `build/rhwp-wrap/n016-publication-2bb4835e/store-probe.ps1`이 실제 저장·조회·스냅샷 읽기·잠금·오류 코드를 원본에서 추출한다. 업무/경로 초기화와 디렉터리 핸들은 폐기 경로의 최소 하니스로 제공한다. 점유 핸들은 읽기를 허용하고 교체를 거절한다. 실행 결과 1건 통과. 최종 게시 오류는 Win32 5였고, 기존 선택 파일과 합성 원본 바이트가 유지됐다. 핸들을 닫고 같은 스냅샷으로 재시도하면 게시와 재조회가 성공했다. `store-probe.log` SHA-256은 `68a55c3eea8102eacc9808ba3ea1260e920a5ff762cb1d71d14c88a2d22408e5`다.

기존 엔진 캐시 두 개는 기준의 래퍼가 요구하는 엔진 심볼과 일치하지 않아 전체 표적을 링크하지 못했다. 새 엔진과 전체 앱 빌드는 시작하지 않았다. 위 Win32 5는 격리 공유 위반에서 나온 결과이며, 앞선 설치본의 Known Folder 오류를 확정하지 않는다. 다음 설치 검수에서는 stderr를 수집하는 자식 프로세스로 HWP/HWPX를 열어 기존 역방향 선택과 소유 읽기 창을 확인하고 `load`/ `save` 행의 단계·번호를 대조해야 한다. 이번에는 실제 창과 설치본, 신규 게시 분기에서의 Known Folder 실패를 실행하지 않았다. OS 정책과 ACL은 변경하지 않았다.
