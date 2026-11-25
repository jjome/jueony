# NR-19 / NR-17 G129 Windows 변환 사본 파일 경계

기준 `d31badc1dc4b18756b04ff208b30105a89ffd842`에서 Windows `문서 열기`의 `configured_open_dialog`와 `validate_document_path`는 HWP·HWPX를 받는다. DOCX·PDF를 검토·승인하고 HWPX에 쓰는 명령은 `jueony-doc`의 CLI에 연결돼 있다. 현재 Windows 문서 열기나 가져오기 메뉴에서 이 흐름을 호출하는 경로는 확인되지 않았다. 참고 파일과 PDF 내보내기는 별도 경로다.

설치 없이 검증 가능한 기존 후보는 CLI의 `review-docx`와 `import-docx --accept-text-loss`다. 검토 응답은 원본 SHA-256, 문단 수와 손실 목록을 제공한다. 지원되는 본문과 빈 문단을 유지하며 표 셀 문단은 XML 순서로 펼친다. 표 구조, 서식, 페이지 배치 및 개체 손실을 알리고, 지원되지 않는 탭·줄 나눔을 가진 입력은 사본 게시 전에 거절한다. PDF CLI는 설치된 신뢰 경로의 `pdftotext`를 요구한다. OCR은 이 경로의 기능 범위 밖이다.

승인 SHA-256을 재검사해 다른 원본은 `SourceChanged`로 거절한다. `save_new_file`은 기존 대상을 `TargetExists`로 거절하며 공유 저장소의 `persist_noclobber`가 검사 뒤 선점된 대상도 덮어쓰지 않도록 한다. 기존 합성 표적 `approved_docx_text_reopens_and_failures_preserve_both_files`의 단언은 읽기 전용 원본의 바이트와 속성, 기존 대상의 바이트, HWPX를 재열었을 때의 한글·보충 평면 문자·빈 문단, 손실 보고 및 제어 문자 거절을 포함한다. 게시 직전 선점은 공유 저장소 소스로 확인했으며 DOCX 표적의 동시 경합 실행으로 입증하지 않았다.

이 변경은 정적 검토 기록이다. 실제 Windows 가져오기·저장·재열기나 CLI 테스트는 이 기준에서 실행하지 않았다. 변환기, AI 등록, vendor 패치에는 변경이 없다.
