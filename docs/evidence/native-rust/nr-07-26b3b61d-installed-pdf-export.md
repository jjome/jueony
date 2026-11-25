# NR-07/08 정규 GUI 일반 PDF 내보내기

점검 기준 `b547e87fed6638ac8747d908dc8d8e02c0d0ef39`, 실행 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 기존 폐기 설치본의 매니페스트·엔진 출처·실행 파일 세 개를 대조했다. [키트 지문](nr-25-26b3b61d-installed-section-consent.md)

이전 취소 검수와 같은 합성 HWP·HWPX 표 문서의 작업 사본을 각각 새 편집기 프로세스로 열었다. 실제 파일 메뉴의 ‘PDF 내보내기’에서 기존 `Verify-NativeInstalledPreviews.ps1`의 `Select-File`을 사용했다. Shell 소유 HWND가 편집기와 일치했고, `[IO.Path]::GetFullPath((Join-Path $scratch $filename))`으로 정규화한 빈 대상에 저장했다. 두 형식 모두 저장창이 닫혔고 편집기는 종료 코드 0을 반환했다. [이전 취소 검수](nr-08-26b3b61d-installed-pdf-export-cancel.md)

경로에 슬래시와 역슬래시가 섞인 진단 실행에서는 소유 HWND는 일치했으나 추가 팝업이 나타나고 저장창이 남았으며 PDF가 생성되지 않았다. 팝업 문구는 읽지 못했다. 경로를 정규화한 새 폐기 실행에서 두 형식 모두 저장됐으므로 이전 관찰을 제품의 내보내기 실패로 판정하지 않는다.

기존 Poppler에서 두 출력 모두 A4 한 쪽(595.28×841.86pt), 표의 `AA AB`·`BA BB`와 `후속 본문`을 확인했다. 두 PDF 바이트는 동일했다. HWP·HWPX 원본과 작업 사본의 SHA-256은 앞선 취소 기록과 일치했다.

최종 로그와 PDF는 `build/task17/26b3b61d/pdf-export-normalized/`에 있다. `run.log` SHA-256 `73ed0eedf8e74e185cbc475dfe8addf0e50f2b97b2fb7b46ff53284c3f69692a`, 두 출력 SHA-256 `c82c736a6093e6861ffd0a0e3375afd73321a7904787dc4754431c631891b4dc`. 새 빌드, 정책·제품·공용 main·진행 문서·원격 변경은 없었다. 한글 2024의 실제 비교는 이 범위에 없다.
