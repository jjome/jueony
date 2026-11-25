# NR-26 Windows PDF 검색·미리보기·명시 동의

로컬 main 점검 기준 `e15f3483f69610f740a9a522a6b40cd58fb0fd49`, 제품 시험 기준 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 실행 파일은 작업 01의 `validation-26b3b61d/test.log`에 기록된 기존 테스트 하니스다. `validation-26b3b61d/source.log` 첫 줄에서 제품 SHA를 확인했다. 아래 `package-27e4b1bc`는 이 스위트가 공유한 캐시 경로다.

| 입력 또는 산출물 | SHA-256 |
| --- | --- |
| `package-27e4b1bc/target/x86_64-pc-windows-gnu/release/deps/win32_pdf_reference_dialog-a370b118cfd1e440.exe` | `42155b30ba9aae74b1ac6813e50e5b21d06c86d672aa833a9610aeadadd260d0` |
| `validation-26b3b61d/test.log` | `7e22a0b94d212f77ea464f39282ad1a460480ac7d4d6f0a4cdc846cc0b1137f7` |
| 기존 절대 경로 `pdftotext.exe` | `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f` |
| 합성 `check-_p43063o/hwpx-1-2.pdf` 원본 및 폐기 사본 | `bc4818624c12f1a6bfdea877dae9a22b83d000fd0601fbb5c603ac02b5be97f0` |
| `build/task17/26b3b61d/pdf-reference-explicit-approval/run.log` | `c809371a9232a19da8a08918202a89ea43d7be5c27adb1a41cd65332b5e64fc9` |

기존 Poppler와 합성 PDF의 출처는 [PDF 사본 검수 기록](nr-25-f2e8e6d9-installed-ai-consent-and-pdf.md)에 있다. PowerShell 프로세스의 TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE을 새 폐기 스크래치에 맞추고 `JUEONY_PDFTOTEXT`와 `JUEONY_PDF_UI_FIXTURE`를 각각 위 도구와 복사한 PDF의 절대 경로로 지정했다. 대화상자 드라이버는 테스트 스레드에만 훅을 설치한다.

```powershell
& $existingTestExe --exact win32_pdf_search_preview_and_explicit_approval --ignored --nocapture --test-threads=1
```

1건 통과, 실패 0, 다른 34건 필터링, 테스트 본체 0.30초, 종료 코드 0. 실제 Win32 연결 자료 선택, 둘째 쪽 검색, 읽기 전용 인용문 미리보기와 별도 전송 확인을 거쳤다. 미리보기의 `둘째 쪽 한글`과 인용 위치 2쪽을 확인했다. 취소에서는 로컬 승인 토큰이 없었으며 확인에서는 토큰을 생성해 소비했다. 하니스 내부의 연결 파일 바이트가 유지됐고 외부 검수에서도 원본 PDF, 폐기 사본, Poppler, 하니스의 해시가 유지됐다. 여기서 확인은 로컬 토큰 소비까지다. 운영 연결·실제 요청, 설치 GUI, 다른 기본 제외 케이스, 새 빌드·설치, 영속 설정, 공용 main·진행 문서·원격 변경은 이번 범위에 없다.
