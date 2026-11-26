# NR-17 R05 · 보호 쪽 미리보기의 글자 굵기

기준 02cceefb0. 화면 투영의 FontWeight를 보호 쪽 GDI CreateFontW에 전달한다. 기존 400 고정값 대신 보통 글자는 FW_NORMAL(400), 굵은 글자는 FW_BOLD(700)이다. 인증 수명, 화면 소유권, 그리기 전 파일 지문 확인과 편집·내보내기 경계에 변경이 없다.

기존 암호화 2쪽 합성 회귀에 1쪽 보통·2쪽 굵은 글자와 반대 쪽 본문 부재를 HWP·HWPX에서 함께 확인하도록 추가했다. git diff --check 및 로컬 Windows 바인딩의 FW_NORMAL/FW_BOLD 값 확인 통과. 기존 캐시를 사용하는 소형 래퍼 스크립트 build/r05-preview-bold/wrapper.ps1은 가용 물리 메모리 1,462,706,176바이트에서 종료 코드 23으로 링크 전에 중단됐다. 로그 build/r05-preview-bold/wrapper.log. 래퍼 실행 및 실제 HWND 글꼴 렌더는 미검증이며 GUI 링크 없음.

## 캐시 재실행

제품 후보 57ab0c6777ce2c929259dccd4f8d0f2612000686, Windows GNU 1.93.1, 기존 엔진 캐시. 메모리 2,968,080,384바이트에서 단일 소형 래퍼 링크 후 protected_selected_page_projects_only_requested_body_in_both_formats 1건 통과(0.09초, 175건 필터링). HWP/HWPX 각 2쪽에서 보통 첫 쪽과 굵은 둘째 쪽의 실제 디코딩된 텍스트 런을 확인하며, 반대 쪽 본문 배제·인증 후 범위 초과·잘못된 암호 거절도 통과했다.

GDI CreateFontW에 대한 400/700 전달과 투영 뒤 및 그리기 직전 원본 파일 재검증은 현재 코드로 대조했다. 이 실행은 실제 GDI 픽셀·HWND나 파일 교체를 재실행하지 않았다. build/r05-preview-bold/wrapper-retry.log SHA-256 1c10c2c79f511bdca27d64bf56e9c9de2f36654c1c3541ad7165a37f5c729514. 정규 앱 링크 없음.
