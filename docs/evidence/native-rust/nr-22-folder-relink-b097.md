# NR-22 연결 참고 폴더 다시 연결

기준 `b097025447f803d12b454d9433b40eedbad8bcca`. 기존 연결 폴더 창에서 다시 연결을 선택하면 현재 업무 개정과 폴더 ID를 기억한다. 새 폴더 선택을 마치면 기존 검증 핸들로 정규 경로를 확인하고, 기존 ID의 경로만 저장한다. 업무 전환·복귀 또는 저장 충돌이 있으면 선택을 적용하지 않는다. 새 업무 개정으로 기존 검색·원본 인용이 만료된다. 제품 동작은 원본 폴더나 파일을 이동하거나 삭제하지 않는다.

기존 Windows GNU 로컬 캐시와 Rust 1.93.1로 실제 Win32 연결 폴더 프로시저와 업무 저장 모듈을 포함하는 작은 하니스를 사용했다. 폴더 선택 응답만 주입했다. 취소 뒤 기존 인용 열기, 선택 중 다른 업무로 전환·복귀한 경우 거절, 테스트에서 원본 폴더를 옮긴 뒤 새 위치 연결과 읽기, 이전 인용 거절, 이웃 링크 및 타 업무 링크의 경로 보존, 원본 바이트 보존을 확인했다. 새로 이동 테스트를 시작하기 전 유효 인용을 취득해 재연결의 만료 경계를 검증했다.

`build/nr22-folder-relink/harness.exe linked_folder_relink_preserves_root_and_rejects_old_citation --nocapture --test-threads=1` 결과는 1건 성공, 0건 실패, 29건 필터링, 0.14초였다. 출력은 같은 디렉터리의 `test.log`에 있다. 실제 OS 폴더 선택기, 설치 UI 및 전체 편집기 링크는 미실행이다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_folder_relink_preserves_root_and_rejects_old_citation -- --test-threads=1
```
