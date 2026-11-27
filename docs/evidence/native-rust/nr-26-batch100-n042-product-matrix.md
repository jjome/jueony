# NR-26 100차 N042 제품 PDF 양성 검수

고정 소스 `1a9deef40458748e2979f5f9a330ba652a567135`, 트리 `659379b21df018723ffef15ce655bb271ccce68d`. 검증된 공식 257의 폐기 복사본에 제품 PDF 오버레이를 적용해 검수했다. 준비 영수증 SHA-256 `1bdf68a39b64aa3527700f0855284fcbce9ce0d4993d51e6431049208178a14b`. 일반·격리 전체 타입 검사, 제품 앱과 문서 CLI 링크가 통과했다.

`n042_export_and_print_worker_input_share_the_pdf_in_both_formats`가 종료 0이었다. HWP·HWPX의 저장, 인쇄 작업에 전달할 PDF, 미리보기 및 실제 `jueony-doc export-pdf`에서 총 8개 PDF를 생성했다. 각 출력은 제품 PDF 독립 검사를 통과했고, SHA-256 `74022453661076bc3f1b0596cd68a3d58eeda203ba38cfe2a796005eba208d78`로 일치했다. 기존 기본 PDF와 구별되는 가시 색 획, 할당 폭, 텍스트 추출과 원점, 이후 한글 획 보존을 검수했다. 실제 프린터는 사용하지 않았다.

PDF 8개, 144·288 DPI PNG, 명령과 로그 등 75개를 `build/nr26/preserved-batch100-n042-matrix`에 지문 대조 후 보관했다. `matrix-result.json` SHA-256 `e2ea5227b56f941634c0c2638c857c9a01e4d19a9c1c5cd1d08a9ca1e0d3d8f2`. 공식 준비 절차의 로컬 제품 패치 등록, 일반·표·링크·여러 쪽 및 표식 이후 기본 출력 대조는 별도 검수 범위다.
