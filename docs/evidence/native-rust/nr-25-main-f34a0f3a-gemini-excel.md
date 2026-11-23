# NR-25 f34a0f3a Gemini·Excel 설치 검수

앱과 래퍼는 `f34a0f3ac532ec753e80d2ddc97a5ca3eb310e24`와 일치했다. [기존 고정 도구와 worktree 캐시](nr-25-offline-kit.md)에서 `cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml`은 3분 57초에 완료됐다. `-IncludeCommandLine -IncludeWorkspaceCommandLine`과 선택 Poppler를 사용한 키트는 `build/nr25/main-f34a0f3a/kit`이다. 패키지 SHA-256은 `2f0b6dbd5ba1d8bb5692e77d0324dcd2c24a11814e8f4b0a787b93fce146e84b`다. [빌드 영수증](nr-25-f34a0f3a/verification-editor-build.json)

## 설치 GUI와 CLI

`apps/editor-native/tests/support/excel_fixture.rs`의 `fixture("worksheets/current.xml", "이전", "48000.00")`을 임시 Cargo example에서 호출해서 합성 XLSX를 만들었다. 생성물 SHA-256은 `51aad2ecd9de96dc2b58ab40ddef85dcc7c495799341d77329ec2b65cfad30e6`다. 설치 검수는 아래 명령으로 수행했다.

```powershell
$run = 'build/nr25/main-f34a0f3a'
./scripts/native-verification/Test-InstalledGeminiExcel.ps1 -BuildRun $run `
  -ScratchDirectory "$run/gui-reproduction" -WorkbookFixture "$run/fixture.xlsx"
```

- Gemini 요청 입력과 외부 전송 확인 화면을 확인하고 송신 전에 취소했다.
- Excel 참고자료에서 `48000` 검색 결과 하나의 위치가 `현행!B1`이며 발췌가 값을 포함함을 확인했다. 공급자 입력 전에 취소했다. XLSX 원본·사본, 합성 업무와 설치 파일의 해시는 유지됐으며 자격 증명 폴더는 생성되지 않았다. [설치 GUI 로그](nr-25-f34a0f3a/gui.txt)
- `Test-InstalledNativeMcp.ps1`로 MCP 부팅·도구 목록, 빈 문서 루트와 선택 Poppler 추출을 확인했다. 같은 설치의 `jueony-workspace.exe`를 `Test-NativeWorkspaceExport.ps1 -Executable <설치 EXE>`로 실행해 두 업무 가져오기·재열기·익스포트 해시 보존을 확인했다. 실행 뒤 패키지 해시를 재검증했다. [MCP 및 Poppler 로그](nr-25-f34a0f3a/installed-qa.txt) · [업무 CLI 로그](nr-25-f34a0f3a/workspace-qa.txt)

## 네트워크 없는 소스 하네스

같은 기준 소스와 Windows GNU 도구에서 `cargo test --locked --offline --release`로 두 필터를 실행했다. `--lib excel_reference`는 2건 통과했다. 승인된 셀 하나만 전송용 데이터에 인코딩하고 손상 ZIP과 모호한 시트를 거부했다. `--bin jueony-editor-native gemini_wire`도 2건 통과했다. 합성 응답의 도구 호출 1건, 로컬 승인 뒤 적용, 무효 라운드·범위·중복·취소 거절을 확인했다. [Excel 하네스 로그](nr-25-f34a0f3a/excel-source.txt) · [Gemini 하네스 로그](nr-25-f34a0f3a/gemini-source.txt)

WinHTTP 루프백은 이전 IPv4 권한 거부 이후 재시도하지 않았다. 실제 공급자 송신과 응답은 미검증이다. 설치 GUI의 업무·보기 저장은 원자 교체가 가능한 폐기 LocalAppData가 필요하다. 실제 사용자 환경, 파일 연결, 네트워크 정책은 변경하지 않았다. [이전 환경 진단](nr-25-optional-poppler.md)
