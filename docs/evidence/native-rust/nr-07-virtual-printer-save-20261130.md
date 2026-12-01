# NR-07 Microsoft Print to PDF 실제 저장

2026-11-30 KST에 격리된 미리보기에서 실제 Windows 인쇄 대화상자의 취소와 승인을 거쳐 Microsoft Print to PDF에 합성 문서 한 건을 제출했다. 시험 입력은 색상 및 비율이 다른 두 쪽이고 미리보기 문서 쪽 순서는 5→3이다.

Windows 드라이버의 저장창은 기본 데스크톱에 나타났다. 격리 시험에서는 이 창을 조작하지 않고 시험 전용 경로를 `DOCINFOW.lpszOutput`에 전달했다. 프린터 설정과 미리보기 PDF를 기존 GDI 작업 경로에서 처리했다. 제품의 대화상자 경로는 출력 위치를 Windows에 맡긴다.

- 가상 프린터가 2쪽, 2장, 잘림 0건으로 작업을 완료했다.
- PDF의 두 A4 MediaBox는 각각 595.32 × 841.92 pt였다. Poppler 렌더에서 빨간 세로 표식(문서 5쪽), 파란 가로 표식(문서 3쪽) 순서를 확인했다.
- 합성 시료에는 원문 텍스트가 없다. 한영 텍스트 검수는 앞선 [CLI·Poppler 대조](nr-07-preview-print-20261130.md)에 기록했다.
- PDF SHA-256은 `7c1ffa421f2f9e4e6b45f4ecf380687961eddbe73445f3e49d4cd4131b92071c`다.

Windows 회귀 시험 소스는 `f4df1bf96`, 구현 브랜치의 대응 커밋은 `461fdbf1d`다. 검증 작업 디렉터리 `build/nr07-f798ac732` 아래 `result-f4df1bf96`과 `virtual-save-output-f4df1bf96`에 실행 결과·PDF·렌더 증거를 보존했다.

설치 목록, 실행 파일 등록 및 일반 설치 경로에서 한글 2024를 확인하지 못했다. 한글 2024 출력 대조와 물리 프린터 출력은 남아 있다.
