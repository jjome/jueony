# NR-07 N042 Print 소유에서 PDF 글리프까지

공식 257 `ccf528d99a449241`의 새 폐기 사본에 `ae06995d0d4b0999fd9a6323b23a739a32f96232`의 좁은 진단 패치를 단독 적용했다. 도구가 확인한 paint 없는 빈 머리말·꼬리말만 허용했다. 기존 일반 rlib의 의존 캐시를 재사용했고 이전 rlib와 EXE는 SHA-256이 같은 별도 사본으로 남겼다. 링크와 합성 HWP·HWPX 실행은 모두 종료 0이었다. [빈 그룹 구조 대조](nr-26-n042-public-print-groups-257.md)

양형식의 Print 본문 소스 `section:0/para:0/char:0`에서 선택한 SVG 표식이 `usvg` 파싱 뒤 단일 Segoe UI Emoji GID 2317에 남았다. 두 형식의 원점은 `[126.346664, 143.6]`이었다. 원래 직사각 Body 클립과 글리프 변환을 확인했고, 표식을 붙인 PDF와 기존 임베딩 PDF의 바이트는 동일했다. Screen, 반복 문자, 여러 런, 복합 클립, 내용 있는 머리말·꼬리말의 거절 대조도 두 형식에서 통과했다.

`build/nr26/preserved-batch93-n042-empty-groups`에 원시 기록 29개를 지문 대조 후 보관했다. HWP/HWPX stdout SHA-256은 `4be6e091eb99f7b92acf7ea6129dd8694bcd55c0407c6c146f74d5f3ce58122f`, `a2686aa2e20ace32b24c5cc38bfdce3f4dc44debf173d3287196d303481dbbe8`다. 두 실행에서 D2Coding 미설치 경고가 있었다. 이 검수는 글리프 소유와 기존 PDF 동등성을 확인했다. 색 paint 슬롯 맞춤은 후속 writer 구현과 제품 실행에서 검수한다.
