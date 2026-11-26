# NR-17 R05 · 보호 쪽 미리보기의 글자 굵기

기준 02cceefb0. 화면 투영의 FontWeight를 보호 쪽 GDI CreateFontW에 전달한다. 기존 400 고정값 대신 보통 글자는 FW_NORMAL(400), 굵은 글자는 FW_BOLD(700)이다. 인증 수명, 화면 소유권, 그리기 전 파일 지문 확인과 편집·내보내기 경계에 변경이 없다.

기존 암호화 2쪽 합성 회귀에 1쪽 보통·2쪽 굵은 글자와 반대 쪽 본문 부재를 HWP·HWPX에서 함께 확인하도록 추가했다. git diff --check 및 로컬 Windows 바인딩의 FW_NORMAL/FW_BOLD 값 확인 통과. 기존 캐시를 사용하는 소형 래퍼 스크립트 build/r05-preview-bold/wrapper.ps1은 가용 물리 메모리 1,462,706,176바이트에서 종료 코드 23으로 링크 전에 중단됐다. 로그 build/r05-preview-bold/wrapper.log. 래퍼 실행 및 실제 HWND 글꼴 렌더는 미검증이며 GUI 링크 없음.
