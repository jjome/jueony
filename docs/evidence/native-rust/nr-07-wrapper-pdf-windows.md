# NR-07 래퍼 PDF 출력 검증

2026-11-23 · Windows x64 GNU · 엔진 `1bf746d86ab660f6` · 개발 빌드

래퍼 Windows 테스트 16개가 통과했다. 새 문서의 전체 2쪽과 지정한 두 번째 쪽의 PDF 바이트를 만들고, 범위 오류 후 원래 문서가 유지되는지 확인했다. 테스트 로그 `build/rhwp-wrap/test-pdf-export.log`의 SHA-256은 `ec76a9abf4522dc2132ad5f9aa7f334da3dd1598102a57a84b4f4a5a46ac24ff`다.

독립 PDF 검사 도구에서 모든 페이지가 `595.28 × 841.86 pt`였고, 각 페이지의 한글 구절을 추출했다. Poppler가 전체 PDF의 두 번째 쪽과 부분 PDF의 한 쪽을 같은 픽셀로 렌더링했다. 두 페이지에서 한글이 잘리지 않고 읽히는 것도 확인했다.

엔진의 문서 페이지와 용지 치수를 사용하며 PDF는 엔진의 인쇄용 렌더링 경로를 따른다. DirectWrite 화면과 글리프 위치 비교 및 실제 Windows 인쇄는 후속 검증이다. [PDF 래퍼 검증 코드](../../../engine/rhwp-wrap/tests/pdf_export.rs)

Jueony 공개 내보내기와 저장 로직의 Windows 검증 23개도 통과했다. 현재 문서 버전에서 지정 쪽의 PDF를 새 파일로 쓰고 내용을 다시 확인했다. 오래된 버전, 잘못된 쪽 범위와 이미 있는 PDF 대상은 거절했다. 내보낸 뒤에도 원래 HWPX는 그 경로로 저장됐다. `build/native-main-migration/undo-probe/pdf-app-test.log`의 SHA-256은 `0b913adebe483389745a76c687b8c99e59f72cca5df572d55a1b22c178482021`다. Windows 창의 내보내기 동작은 이 공개 경로를 연결하는 별도 작업이다. [PDF 앱 검증](../../../apps/editor-native/tests/native_pdf_flow.rs)

Windows 창에 `Ctrl+Shift+E` 파일 명령을 연결했다. 현재 문서의 전체 쪽을 새 절대 `.pdf` 경로에 저장한다. 단축키 조건, 기존 파일 거절, 원본 경로와 미저장 상태 유지가 포함된 Windows 앱 검증 53개가 통과했다. `build/rhwp-wrap/test-editor-pdf-window.log` SHA-256은 `0a0d0502e9e71e892ac3cc213080b62c5205a76f321fb7f4ba1bb9966d36bed4`다. [창 명령](../../../apps/editor-native/.dosa/window.md)
