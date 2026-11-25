# NR-22 외부 단일 참고 파일 연결

기준 `9a797b58a57be7bacc650d3e10734f91ce468936`. 기존 연결 폴더는 폴더 아래 파일 목록 및 읽기를 제공하고, 임시 첨부는 현재 채팅 수명에 묶인다. 새 `WorkspaceStore` 포트는 명시 선택한 파일의 정규 경로, 파일 ID, 사용자 표시명과 연결 ID를 기존 업무 스냅샷에 저장한다. 원본 본문은 저장하지 않는다. 선택 파일만 읽으며 폴더 연결과 업무 작업 루트는 그대로 유지한다.

열기와 크기·경로 검증에는 기존 Windows 읽기 전용 핸들 경로를 사용한다. 현재 업무와 연결 ID를 확인한 뒤 읽으며 게시 전에 업무 개정을 재확인한다. 파일 ID가 달라진 원본은 거절한다. 업무당 기존 선택 상한과 같은 64개를 허용한다. 이전 스냅샷의 새 필드는 빈 목록으로 읽는다. 해제는 연결 메타데이터만 삭제한다.

Windows GNU Rust 1.93.1과 기존 오프라인 엔진 의존성에서 현재 래퍼 및 네이티브 라이브러리 테스트를 `rustc --emit=metadata`로 타입 검사했다. 결과 로그는 `build/nr22-single-file/result.log`다. 새 링크와 테스트 실행은 대기 상태다. 합성 표적은 표시명과 재열기, 중복 경로, 다른 업무, 동일 바이트 파일 교체, 연결 해제와 원본·이웃 파일 바이트 보존을 검사하도록 작성했다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib single_file_link_reopens_with_its_name_and_never_grants_neighbor_access -- --test-threads=1
```

제품 UI, 색인·인용 연결, 표시명 변경, 설치 검수는 후속 범위다.

## Windows 실행 결과

구현 커밋 `401ea6e423af2cca6bde9318cd9241de89e6882e`에서 현재 작업트리의 `workspaces` 모듈과 테스트를 독립 하니스로 링크했다. Rust 1.93.1과 기존 256패치 Windows GNU 라이브러리 캐시를 재사용했다. 하니스에서 모델 설정의 비공개 생성자 호출을 기존 공개 공급자별 생성자에 연결했고, 제품 코드나 업무 저장 구현은 바꾸지 않았다. 전체 편집기는 링크하지 않았다.

`build/nr22-single-file/harness.exe single_file_link_reopens_with_its_name_and_never_grants_neighbor_access --nocapture --test-threads=1` 결과는 1건 성공, 0건 실패, 23건 필터링, 0.11초였다. Windows에서 표시명 재열기, 중복 연결 거절, 두 업무 간 격리, 동일 바이트 교체 거절, 연결 해제 후 이전 저장소 인스턴스의 읽기 거절 및 원본·이웃 파일 바이트 보존을 확인했다.

`build/nr22-single-file/run.log` SHA-256 `4e9da21c77dd669d3154c23ea5af592a32ad6e7e5dae989006f234e3f4a7da68`.
