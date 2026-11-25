# NR-17 G129 파일 메뉴의 디지털 PDF 텍스트 사본

기준 `80ce5841`. 비어 있던 파일 명령 `1802`에 PDF → 새 HWPX 텍스트 사본을 연결했다. Word 명령 `1801`은 기존 검토와 동작을 유지하며 새 HWPX 대상 선택, 기본값이 거절인 검토 창, 별도 탭 열기를 PDF와 공유한다. AI 명령 1655–1657의 경로는 변경 범위 밖이다.

기존 CLI PDF 검토와 저장 구현을 앱·CLI 공용 모듈로 옮겼다. 원본 및 추출 계획의 SHA-256 스키마, 64쪽·256줄·128 KiB 추출 텍스트 제한과 새 파일 전용 규약을 유지했다. PDF 원본과 추출 텍스트를 승인 후 다시 검증한다. 검토 창은 원본·대상 경로, 쪽 수, 비어 있는 쪽 번호, 두 SHA-256, 읽기 순서·서식·개체 손실 및 OCR 범위를 표시한다. 저장은 기본 거절을 바꿔 명시적으로 승인한 뒤에만 실행하며 성공한 사본은 별도 탭에서 연다.

실행에는 준비된 Windows GNU 캐시와 공식 256패치 엔진 `2d33cc40da36477e`를 사용했다. 매니페스트 패치 해시 256개가 기준과 모두 일치했다. 기존 Poppler 26.07.0 실행 파일 SHA-256은 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`이다. 프로세스의 `JUEONY_PDFTOTEXT`에 기존 절대 경로를 지정했다. 자동 설치, 검색, 다운로드 및 OCR은 사용하지 않았다.

합성 PDF는 1쪽 `First page`, 2쪽 빈 페이지, 3쪽 `Last page`다. 격리 경로 `build/rhwp-wrap/nr17-g129-pdf`에 `make-fixture.ps1`, `run.ps1`, `cli.ps1`을 보존했다. 각 도구는 Windows GNU의 검증된 로컬 캐시를 읽어 사용한다.

```powershell
$d = 'build/rhwp-wrap/nr17-g129-pdf'
& "$d/make-fixture.ps1" "$d/three-pages.pdf"
& "$d/run.ps1" -Metadata
& "$d/run.ps1"
& "$d/cli.ps1"
```

Win32 테스트 실행에는 `JUEONY_IMPORT_TEST_PDF`와 `JUEONY_PDFTOTEXT`가 필요하다. 테스트 선택용 파일 대화상자 대역은 실제 Shell 대화상자를 조작하며, 검토 취소와 정상 승인은 실제 Win32 메시지 상자 버튼을 사용한다. 원본과 대상 경합을 재현할 때만 검토 승인 대역을 사용한다.

## 검증 결과

- Windows 메타데이터 확인 종료 0. 실제 비활성 데스크톱의 PDF 표적 1건 통과. 원본 선택 취소와 검토 창 취소는 출력 없이 끝났다. 검토 후 원본 바이트를 바꾸면 거절됐다. 검토와 저장 사이에 생긴 대상은 그대로였다. 정상 승인에서만 활성 탭과 다른 새 탭에 사본이 열렸고 재열기에서 1·3쪽 텍스트 및 빈 2쪽을 확인했다. 합성 경합 이후 원상 복원한 PDF의 원본 바이트는 정상 가져오기 뒤에도 일치했다.
- 기존 1801 DOCX의 Shell 선택·승인·원본 및 대상 경합 표적 1건 통과.
- 새 CLI의 미설정·상대 추출기 경로, 위조된 계획 해시와 기존 대상 저장을 거절했다. 승인 사본은 3쪽으로 재열렸고 원본과 기존 대상 SHA-256은 보존됐다. 27e4b1bc의 정규 CLI와 같은 입력의 검토 JSON이 바이트 단위로 일치했다.
- 전체 Cargo·정규 설치 키트 및 외부 PDF는 실행하지 않았다. 신규 링크 전에 가용 물리 메모리 2 GiB 이상을 확인했다.

GUI 로그 SHA-256 bd6ee363c5edae4ba879bc6f090ea637b86cd844c91b1d031e3e6dec240f7c52. CLI 로그 SHA-256 fb7d52ccf47e38ce076c1ddbe2991f1889b56b732d9ff46ca6e529437d9a1cd5. DOCX 로그 SHA-256 aa3577cd7e96a2980cf59d009ca69c4ecfc7d925960ce2ec96682ed22a9fd89a.

## 합성 PDF 재현

아래 스크립트를 make-fixture.ps1로 저장한 뒤 새 출력 경로를 인수로 지정한다.

```powershell
param([string]$Output)
$rows=@(
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Count 3 /Kids [3 0 R 4 0 R 5 0 R] >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 6 0 R >> >> /Contents 7 0 R >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 6 0 R >> >> /Contents 8 0 R >>',
  '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>'
)
foreach($text in 'First page','Last page'){
  $data="BT /F1 12 Tf 72 700 Td ($text) Tj ET"
  $rows+="<< /Length $($data.Length) >>`nstream`n$data`nendstream"
}
$pdf="%PDF-1.4`n"
$offsets=@(0)
for($i=0;$i -lt $rows.Count;$i++){
  $offsets+=$pdf.Length
  $pdf+="$($i+1) 0 obj`n$($rows[$i])`nendobj`n"
}
$xref=$pdf.Length
$pdf+="xref`n0 $($offsets.Count)`n0000000000 65535 f `n"
foreach($offset in $offsets | Select-Object -Skip 1){ $pdf+=("{0:D10} 00000 n `n" -f $offset) }
$pdf+="trailer`n<< /Size $($offsets.Count) /Root 1 0 R >>`nstartxref`n$xref`n%%EOF`n"
[IO.File]::WriteAllText([IO.Path]::GetFullPath($Output),$pdf,[Text.Encoding]::ASCII)
```
