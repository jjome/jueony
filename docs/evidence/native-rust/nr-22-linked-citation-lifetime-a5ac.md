# NR-22 연결 인용 승인 수명

기준 `a5accd6818c1192a895b07d2a7edf018080821b1`. 네이티브 검색 게시에 사용하는 읽기 전용 원본 핸들을 선택 인용의 최종 승인에도 사용한다. 업무 개정, 연결 경로, 파일 ID와 SHA-256을 검증한다. 첫 확인의 핸들은 승인 창을 열기 전에 닫고, 승인 후 다시 얻은 핸들은 전송 데이터가 만들어질 때까지 유지한다. 인용은 메모리의 선택 객체다.

기존 256패치 Windows GNU 의존성 캐시와 Rust 1.93.1을 사용해 현재 승인 모듈만 링크했다. `build/nr22-linked-lifetime/harness.exe --nocapture --test-threads=1`은 1건 통과, 0건 실패, 0.19초였다. 합성 HWPX로 내용 수정, 동일 바이트 교체, 검증 핸들 유지 중 이동 거절, 핸들을 닫고 이동한 원본 거절, 다른 업무, 승인 중 연결 해제 및 해제 후 이전 승인 재시도 거절을 확인했다. 최종 원본 바이트는 초기 상태와 같았다. 실행 로그는 `build/nr22-linked-lifetime/test.log`에 있다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native approved_workspace_source_is_rechecked_for_external_changes -- --test-threads=1
```

구본 제외는 기존 질문 순위 경계를 사용한다. 이 브랜치에서는 순위나 설치 UI를 다시 실행하지 않았다. [기존 구본 제외 설치 검수](nr-22-n033-a3b1c564-installed-editions.md)
