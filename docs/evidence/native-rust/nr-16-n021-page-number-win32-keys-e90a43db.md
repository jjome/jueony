# N021 Ctrl+N과 뒤따르는 P의 Win32 입력 검수

기준 `e90a43db81fd377e441dbd97d921d3afdd6fe32f`. 쪽 번호 래퍼 후보는 `748e647df8f512a2e38acb0c80ac64b7e8c64b66`이다. 폐기 프로필과 독립 데스크톱의 실제 편집 창에 합성 키 메시지를 보냈다. 합성 HWP의 본문을 연 상태에서 Ctrl+N을 보내면 바로 새 빈 문서가 열렸다. 이어서 P 키 및 일반 문자 메시지를 보냈을 때 새 문서에 p가 입력됐다. 원본 HWP 파일은 그대로였다. 기존 앱은 Ctrl+N을 쪽 번호 접두 키로 보류하지 않는다.

`build/n021-page-number/build-app.ps1`을 기존 Windows 오프라인 캐시에서 한 코드 생성 잡으로 실행했다. `run-key.ps1`의 정확 표적 `window::window_tabs_test::n021_ctrl_n_opens_a_new_document_without_arming_page_number_position`이 0.23초에 종료 0이었다. 로그는 window-build.log 및 Key-run.log, Key-exit.log다.

현재 메뉴는 용지 설정·본문 줄 번호를 파일 메뉴에서 제공한다. 쪽 번호 전용 메뉴와 1822 배선은 이 후보에 추가하지 않았다. 키 매핑, 실제 사용자 설정은 변경하지 않았다. 제품 적용 UI의 작업공간 보호·조합·모달 취소는 후속 검증 범위다.
