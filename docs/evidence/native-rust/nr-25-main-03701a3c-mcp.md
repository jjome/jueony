# NR-25 03701a3c 설치 MCP와 동봉 Poppler

앱과 래퍼는 `03701a3ce28e5355a2af88ed69c505f9418152d8` 기준이다. [기존 고정 도구·엔진과 worktree 캐시](nr-25-offline-kit.md)를 사용했다. `cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml`은 4분 26초에 완료됐다. `Package-NativeEditor.ps1 -IncludeCommandLine`과 선택 Poppler 인수가 있는 `New-NativeEditorOfflineKit.ps1`로 `0.1.0-main.03701a3c`를 묶었다.

| 로컬 산출물 | SHA-256 |
|---|---|
| `build/nr25/main-03701a3c/kit/package/package.json` | `c198eabd6b53186350da2f59b6496555c95e929762a7e8c7cfdca9b132b9ec52` |
| `kit/poppler/poppler.json` | `a72771c97bada2fd67e09d27e767ec788bc087665fc02ed8693a19eb84260e9e` |
| [빌드 영수증](nr-25-03701a3c/verification-editor-build.json) | `0aea4d54d070f9161b10ea1b971ca6fdec64d1d0d0b695fd7895de3210b95f5a` |
| [MCP 응답](nr-25-03701a3c/mcp-stdio.json) | `61c16897b664bdc589e625837b67e8688db57837641b9b683b8dc32359002ea2` |

```powershell
$run = 'build/nr25/main-03701a3c'
./scripts/native-verification/Test-InstalledNativeMcp.ps1 -BuildRun $run `
  -ScratchDirectory "$run/mcp-reproduction" -PdfFixture $syntheticPdf
```

설치된 `jueony-doc.exe --help`에 `mcp <absolute-document-root>`가 표시됐다. 설치 CLI를 빈 임시 문서 루트, 시스템 PATH와 임시 TEMP/TMP로 시작했다. `JUEONY_PDFTOTEXT`는 MCP 자식 환경에서 제거했다. 표준 입출력으로 초기화 전 목록 거절, 프로토콜 `2025-11-25` 초기화, 알림 전달 뒤 `jueony_save_edited_copy` 단일 도구 및 원본 SHA-256 입력 스키마를 확인했다. EOF로 정상 종료했고 문서 루트는 비어 있었다. 설치 패키지 해시도 유지됐다. 승인 편집 도구는 이 부팅·목록 검사에서 호출하지 않았다.

별도 프로세스 진단은 키트 안의 Poppler 절대 경로를 사용했다. 시스템 PATH에서 합성 PDF 첫 페이지 추출이 통과했다. 검수에는 기존 `check-_p43063o/hwp-1-2.pdf`를 사용했다. 동봉 바이트는 현 검증용 로컬 Poppler 세트이며 재배포 고지 확인은 별도다. [Poppler 출처와 진단 절차](nr-25-optional-poppler.md)

MCP 표준 입출력은 TCP 연결 없이 검증했다. WinHTTP 검수에는 IPv4 `127.0.0.1` 접속이 허용되는 격리 프로세스가 필요하다. 설치 GUI 업무·보기 저장에는 Windows Shell이 반환하는 폐기 LocalAppData에서 같은 디렉터리의 기존 파일을 원자적으로 교체할 수 있어야 한다. 이번 차수에는 두 차단을 재시도하거나 정책을 변경하지 않았다.
