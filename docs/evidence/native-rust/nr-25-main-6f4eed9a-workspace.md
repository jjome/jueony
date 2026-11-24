# NR-25 6f4eed9a 업무 CLI 선택 설치

앱·래퍼 소스는 `6f4eed9a41ea7ab6de0c52b6d09370e91e3f21ac`와 일치했다. [기존 고정 도구와 worktree 캐시](nr-25-offline-kit.md)로 `cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml`을 4분 7초에 완료했다. 패키저에 `-IncludeCommandLine -IncludeWorkspaceCommandLine`을 지정했다. 선택 Poppler를 포함한 키트는 `build/nr25/main-6f4eed9a/kit`에 있고 패키지 매니페스트 SHA-256은 `4c7299641bb61a48eaac729fe08f325f0c0ad7f9b8b343bcd21d83c6af03efc6`이다. 빌드 영수증의 SHA-256은 `d8b87fd9fc5b7bc26e7111eea08453f9ade6825db3d29a1612e090b3a587db3d`이다.

## 합성 패키저 회귀

`test-package-native-editor.ps1 -ScratchDirectory build/nr25/workspace-cli-synthetic-retry` 통과. 기존 매니페스트에 선택 필드가 없는 경우와 명시적으로 두 CLI를 포함한 키트를 검사했다. 업무 CLI를 설치 후 변조하면 해시 검증이 거절했다. 최초 실행에서 생략 필드에 대한 Boolean 바인딩 오류를 발견했고, 명시 변환을 추가한 후 새 폴더에서 통과했다.

## 실제 설치 실행 파일

- `Test-InstalledNativeMcp.ps1 -BuildRun build/nr25/main-6f4eed9a -ScratchDirectory <새 폴더> -PdfFixture <합성 PDF>` 통과. 설치된 `jueony-doc.exe`의 MCP 부팅과 단일 도구 목록, 빈 문서 루트 보존, 동봉 Poppler 추출을 확인했다.
- `Test-NativeWorkspaceExport.ps1 -Executable <설치 폴더의 jueony-workspace.exe>` 통과. 도움말과 미리보기, 소스 지문 확인 후 가져오기, 다음 프로세스의 재열기를 확인했다. 두 업무의 메시지가 각 업무에 유지됐고, 별도 임시 프로필은 비어 있었다. 합성 익스포트 SHA-256 `a8c9de70f3106e27da226af5ae7d9579d40707b288a5c0c6e00013c69f0f8d65`이 유지됐다. 별도 빈 작업 폴더로 모두 0인 SHA-256을 넘긴 가져오기는 종료 코드 1로 거절됐고 원본과 빈 대상이 유지됐다.
- 두 설치 EXE의 실행 전후 SHA-256과 설치 패키지 전체를 다시 검증했다. 결과와 영수증은 [검수 파일](nr-25-6f4eed9a/)에 있다.

가져오기 CLI는 명시한 worktree 임시 대상을 사용했다. 실제 사용자 프로필, 파일 연결, 네트워크 정책을 변경하지 않았다. 실제 설치 GUI의 업무·보기 저장에는 원자 교체 가능한 폐기 LocalAppData가 필요하다. WinHTTP는 IPv4 루프백이 허용되는 별도 격리 환경에서 검수해야 한다. 배포 시 Poppler 재배포 권한과 고지 확인도 남아 있다. [기존 차단과 조건](nr-25-optional-poppler.md)
