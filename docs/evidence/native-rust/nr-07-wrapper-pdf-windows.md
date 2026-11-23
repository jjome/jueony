# NR-07 래퍼 PDF 출력 검증

2026-11-23 · Windows x64 GNU · 엔진 `1bf746d86ab660f6` · 개발 빌드

래퍼 Windows 테스트 16개가 통과했다. 새 문서의 전체 2쪽과 지정한 두 번째 쪽의 PDF 바이트를 만들고, 범위 오류 후 원래 문서가 유지되는지 확인했다. 테스트 로그 `build/rhwp-wrap/test-pdf-export.log`의 SHA-256은 `ec76a9abf4522dc2132ad5f9aa7f334da3dd1598102a57a84b4f4a5a46ac24ff`다.

독립 PDF 검사 도구에서 모든 페이지가 `595.28 × 841.86 pt`였고, 각 페이지의 한글 구절을 추출했다. Poppler가 전체 PDF의 두 번째 쪽과 부분 PDF의 한 쪽을 같은 픽셀로 렌더링했다. 두 페이지에서 한글이 잘리지 않고 읽히는 것도 확인했다.

엔진의 문서 페이지와 용지 치수를 사용하며 PDF는 엔진의 인쇄용 렌더링 경로를 따른다. DirectWrite 화면과 글리프 위치 비교, 사용자 선택 파일 저장 연결, 실제 Windows 인쇄는 후속 검증이다. [PDF 래퍼 검증 코드](../../../engine/rhwp-wrap/tests/pdf_export.rs)
