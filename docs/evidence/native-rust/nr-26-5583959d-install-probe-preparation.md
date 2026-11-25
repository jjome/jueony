# 5583959d 설치 검수 준비

main 점검 `03ccd621be97bf889aa6aad6d71ce1813e1640e7`, 목표 제품 `5583959d36f2cd6f9d95b509210d962016ca5e5a`. 작업 01의 `package-5583959d/offline-kit` 게시를 확인한 뒤 제품 출처·아카이브·패키지 매니페스트·엔진 출처·실행 파일 지문을 대조한다. 준비 단계 마지막 조회에서는 키트가 아직 없었다. 아래 설치 결과는 미실행이다.

- DOCX는 이전 단일 2×2 표 합성 시료에 ‘앞 합성 문단’과 ‘뒤 합성 문단’을 추가했다. `build/task17/5583959d/bookended-table.docx`의 SHA-256은 `171810d72b7cbd219aa9870fbde32c7b09892074edbef0a6c747ad475e8ff25a`이다. 설치 CLI에 `review-docx <시료>` → `import-docx --accept-text-loss <시료> <새 HWPX> <source_sha256>` → `inspect <새 HWPX> 1`을 실행한다. HWPX 섹션 XML에서 앞 문단·표·뒤 문단 순서와 빈 셀을 포함한 네 셀을 확인하고 원본 해시를 대조한다.
- N016은 `Invoke-InstalledN016StderrProbe.ps1 -Harness <고정 소스/scripts/native-verification/Test-InstalledN016CellField.ps1> -SourceRoot <고정 소스> -Kit <공식 offline-kit> -ScratchDirectory <새 경로> -Revision 5583959d36f2cd6f9d95b509210d962016ca5e5a -ExpectedArchiveSha256 <생산자 지문> -CaptureSaveNotice`를 빈 폐기 Known Folder에서 실행한다. 형식·PID별 stderr와 최초 닫기 직후 화면을 확인한다. 읽기 전용 창·소유자·역방향 선택, 새 프로세스 복원, 게시 오류와 ‘누름틀 선택 위치를 저장할 수 없습니다.’ 안내를 따로 판정한다.

고정 스크립트와 시료를 준비했고 PowerShell 구문 검사 및 화면 캡처 삽입 지점이 한 곳임을 확인했다. 새 빌드·제품·운영 프로필·공용 main·진행표 변경은 없었다.
