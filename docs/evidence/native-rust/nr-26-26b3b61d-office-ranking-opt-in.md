# NR-26 Windows Office 혼합 자료 순위·인용 기본 제외 검수

로컬 main 점검 기준 `e3661d5f903e6147f831c3c4002dcaea04c32db1`, 실제 하니스 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 작업 01의 `validation-26b3b61d/source.log`와 `test.log`를 대조하고, 거기에 기록된 기존 main 테스트 바이너리 `package-27e4b1bc/target/x86_64-pc-windows-gnu/release/deps/jueony_editor_native-a818401e3ff8384b.exe`를 사용했다. 하니스 SHA-256은 `d240dbbb35abe4c02032686d3b26ad66962c273070f7e00b13eb149a87d0b76c`였다.

새 폐기 스크래치에 프로세스 전용 TEMP·TMP·USERPROFILE·APPDATA·LOCALAPPDATA를 지정했다. `JUEONY_PDFTOTEXT`는 기존 Poppler의 절대 경로이며 SHA-256은 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`다. 두 실행 파일의 해시는 실행 전후 일치했다. 하니스가 생성한 XLSX·PDF·DOCX만 사용했다.

```powershell
& $existingMainTestExe --exact reference_selection_dialog::office::tests::office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits --ignored --nocapture --test-threads=1
```

1건 통과, 0건 실패, 255건 필터링, 테스트 본체 0.32초, 종료 코드 0. `CITE-48000` 검색 결과는 XLSX의 C1·C2·C10, PDF의 1·3쪽, DOCX의 1·3문단 순서였다. 일곱 인용의 정확한 UTF-8 바이트 범위와 미리보기 텍스트가 일치했다. 다른 출처로 바꾼 인용은 `StaleCitation`, 교체된 DOCX의 이전 인용은 `SourceChanged`로 거절됐다. 새 검색 묶음에서도 이전 인용이 거절됐다. 각 형식 교체 후 해당 파일의 이전 인용이 만료되고 다른 두 파일의 인용은 계속 읽혔다.

실행 로그 `build/task17/26b3b61d/opt-in-office-ranking/run.log`의 SHA-256은 `d6f2d1522a3f651916da58fe29be8f7d24c43ec4fa974793dff05d0fc6fd1718`이다. 중복 통합 하니스, 외부 요청, 새 빌드·설치, 사용자 프로필과 공용 main·진행 문서·원격 변경은 없었다.
