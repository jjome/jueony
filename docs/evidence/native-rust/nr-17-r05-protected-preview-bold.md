# NR-17 R05 · 보호 쪽 미리보기의 글자 굵기

기준 02cceefb0. 화면 투영의 FontWeight를 보호 쪽 GDI CreateFontW에 전달한다. 기존 400 고정값 대신 보통 글자는 FW_NORMAL(400), 굵은 글자는 FW_BOLD(700)이다. 인증 수명, 화면 소유권, 그리기 전 파일 지문 확인과 편집·내보내기 경계에 변경이 없다.

기존 암호화 2쪽 합성 회귀에 1쪽 보통·2쪽 굵은 글자와 반대 쪽 본문 부재를 HWP·HWPX에서 함께 확인하도록 추가했다. git diff --check 및 로컬 Windows 바인딩의 FW_NORMAL/FW_BOLD 값 확인 통과. 기존 캐시를 사용하는 소형 래퍼 스크립트 build/r05-preview-bold/wrapper.ps1은 가용 물리 메모리 1,462,706,176바이트에서 종료 코드 23으로 링크 전에 중단됐다. 로그 build/r05-preview-bold/wrapper.log. 래퍼 실행 및 실제 HWND 글꼴 렌더는 미검증이며 GUI 링크 없음.

## 캐시 재실행

제품 후보 57ab0c6777ce2c929259dccd4f8d0f2612000686, Windows GNU 1.93.1, 기존 엔진 캐시. 메모리 2,968,080,384바이트에서 단일 소형 래퍼 링크 후 protected_selected_page_projects_only_requested_body_in_both_formats 1건 통과(0.09초, 175건 필터링). HWP/HWPX 각 2쪽에서 보통 첫 쪽과 굵은 둘째 쪽의 실제 디코딩된 텍스트 런을 확인하며, 반대 쪽 본문 배제·인증 후 범위 초과·잘못된 암호 거절도 통과했다.

GDI CreateFontW에 대한 400/700 전달과 투영 뒤 및 그리기 직전 원본 파일 재검증은 현재 코드로 대조했다. 이 실행은 실제 GDI 픽셀·HWND나 파일 교체를 재실행하지 않았다. build/r05-preview-bold/wrapper-retry.log SHA-256 1c10c2c79f511bdca27d64bf56e9c9de2f36654c1c3541ad7165a37f5c729514. 정규 앱 링크 없음.

## 18차 격리 HWND 회귀 후보

기존 두 쪽 선택 HWND 시료의 둘째 쪽 본문에 굵게를 지정했다. 성공한 TextOutW 직후, 선택된 GDI 폰트의 LOGFONTW.lfWeight를 조회해 엔진 런의 보통/굵게와 맞는지 확인한다. 격리 시험 기능에만 굵은 성공 런 수와 불일치 수를 노출한다. 선택한 2쪽은 굵은 성공 런 1개 이상과 불일치 0개를 요구한다. 파일 교체 뒤 다시 그리기 거절에서는 두 수치 모두 0이다. 기존 메타데이터/취소/파일 교체 포트와 로그 경계는 유지한다.

정확 필터

- window::window_tabs_test::window_protected_open_test::native_protected_selected_page_hwp
- window::window_tabs_test::window_protected_open_test::native_protected_selected_page_hwpx

이 검사는 실제 선택한 GDI 논리 폰트의 굵기를 사용한다. 글리프 픽셀 두께는 측정하지 않는다. 18차 통합 링크·두 필터 실행 전까지 HWND 결과는 미검증이다.
격리 Win32 포함 Windows GNU 메타데이터 검사 종료 0. build/r05-preview-bold/ui/type.ps1 -Metadata, type.log SHA-256 b63d0cf465c64151833f4d2564402e343f55a0d9e6222581c4724a6eace21178.
