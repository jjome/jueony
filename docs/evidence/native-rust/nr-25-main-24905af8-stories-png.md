# NR-25 24905af8 설치 CLI와 문서 편집

빌드 소스는 `24905af8c8f611cc623ca0250e62c382bcd3ec2c`였다. [기존 Windows GNU Rust 1.93.1 도구와 고정 엔진](nr-25-offline-kit.md)을 사용했다. `cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml`은 3분 56초에 완료됐다. 문서 CLI, 업무 CLI와 선택 Poppler를 포함한 키트는 `build/nr25/main-24905af8/kit`에 있다. 앱 매니페스트 SHA-256은 `49f3acd354071df1836441f95b3228fedc6c5de859c12c2d78b7af7e44afbdf8`다. [빌드 영수증](nr-25-24905af8/verification-editor-build.json)

## 설치 CLI

`Test-InstalledNativeMcp.ps1`로 문서 CLI의 표준 입출력 MCP 부팅·목록과 빈 문서 루트 보존, 동봉 Poppler 추출을 확인했다. 실제 설치된 `jueony-workspace.exe`로 `Test-NativeWorkspaceExport.ps1`을 실행해 합성 업무 2개의 가져오기·다음 프로세스 재열기와 원본 익스포트 해시를 확인했다. 설치 디렉터리도 재검증했다. [설치 CLI 로그](nr-25-24905af8/installed-qa.txt) · [업무 로그](nr-25-24905af8/workspace-qa.txt)

## 설치 GUI

```powershell
$run = 'build/nr25/main-24905af8'
./scripts/native-verification/Test-InstalledStoriesAndPicture.ps1 `
  -BuildRun $run -ScratchDirectory "$run/gui-reproduction"
```

사용자 데이터 없는 Codex 격리 Known Folder에서 실제 설치 EXE를 실행했다. 세 HWPX 픽스처의 전용 사본을 열고 기존 저장 메뉴로만 저장했다. 재열기 후 머리말, 그림 캡션 마지막 문단, PNG 크기 3750×2100 HWPUNIT를 각 모달에서 확인했다. PNG는 부유에서 인라인 배치로 바꾼 뒤 다시 연 사본에서 크기를 조정했다. ZIP 내 PNG 데이터, untouched 합성 사본과 원본 픽스처, 설치 패키지의 SHA-256을 보존했다. [설치 GUI 로그](nr-25-24905af8/gui.txt)

앞선 시도에서는 새 이름 저장 대화상자의 자동 입력이 완료되지 않았다. 크기 변경 검사에는 캡션용 그림과 첫 쪽에 투영되지 않는 부유 그림도 시도했으나 재열기로 확인하지 못했다. 통과 검수는 첫 쪽에 투영되는 `floating-behind-text-png.hwpx`와 전용 사본의 기존 저장을 사용했다. 이 검수는 설치본 HWPX 범위다. [기존 HWP·HWPX 소스 하네스](nr-15-win32-png-properties-integration.md) · [머리말·캡션 근거](nr-14-nr-15-win32-integration.md)

이전 설정 쓰기 검수에는 원자 교체가 가능한 폐기 LocalAppData가 필요하다. WinHTTP 루프백에는 IPv4 `127.0.0.1` 연결이 허용된 격리 프로세스가 필요하다. 기존 제한을 재시험하거나 정책·사용자 설정을 변경하지 않았다.
