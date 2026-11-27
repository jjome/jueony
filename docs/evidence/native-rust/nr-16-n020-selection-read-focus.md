# N020 선택 범위 읽기 모달의 창 소유와 키보드

기준 `b223cf92fa115441069b32af46faae567b9b2312`. 문단 스타일 대신 N016과 같은 로컬 읽기 계열의 실제 ‘선택 범위 읽기 확인’ 메뉴를 사용한다. 기존 읽기 시험은 승인된 정확한 범위와 파일·업무·탭 변경 거절을 다룬다. 이번 표적은 제목이 다른 승인·결과 모달에서 HWND 소유와 초점 이동을 확인한다.

기존 격리 데스크톱 하니스가 별도 자식에서 동명의 HWP·HWPX 탭과 합성 업무를 연다. 각 형식에서 선택을 고정하고 승인 창을 Escape로 취소한 뒤 다시 열어 Enter로 승인한다. 결과는 선택한 한 문자여야 한다. 두 모달 모두 주 창 비활성화, 버튼의 표시 이름, 표준 대화상자 Tab 이동, 주 창에 전달된 새 탭 메뉴 명령 차단을 확인한다. 닫힌 뒤 초점이 편집기로 돌아오고 문서 지문, 탭, 선택, 리비전, dirty 상태와 양쪽 원본 바이트가 유지되어야 한다.

이번 후보는 제품 동작을 변경하지 않는다. 표준 Win32 대화상자에 합성 키 메시지를 전달하는 검사이며, 물리 키보드·스크린리더·한글 2024는 별도 검수 범위다. `git diff --cached --check`를 통과했고 새 타입 검사·링크·실행은 통합 슬롯에 남아 있다.

```powershell
& $isolatedExe --exact window::window_tabs_test::window_read_focus_test::n020_selection_read_modal_keeps_keyboard_and_tab_ownership --ignored --test-threads=1 --nocapture
```

## 57차 파일 바인딩 교정

통합 교정 `c2dcba99a94a83a35f5169d9b032a014570d7dcb`의 exact는 `window_read_focus_test.rs:57`에서 `NoFileBinding`으로 종료 101이었다. 시험은 빈 초기 탭 뒤에 파일 탭 두 개를 더 만들었고, 마지막 탭에서 정방향으로 순환해 초기 빈 탭을 선택했다. 승인·키보드 단언에는 도달하지 못했다.

기존 정상 재열기 하니스와 같이 폐기 보기 프로필과 초기 프레임을 설정한다. HWP를 초기 탭의 파일 열기 포트로 바인딩하고 HWPX만 새 파일 탭으로 연다. HWPX에서 한 번 역방향으로 순환해 HWP를 선택하며 각 승인 전에 탭 ID, 실제 경로, 형식 및 파일 지문을 확인한다. `c2dcba99`의 `Paragraph` import는 이 후속의 기준에 이미 포함되어 있다. 정적 diff 검사만 수행했으며 교정본 Win32는 재실행 대기다.

## 독립 재시험 입력

기준 5defcf28c. 784af0aed → d4e2e6667, c2dcba99a의 window_read_focus_test.rs만 → 7c6868467, debf77a1 → 17bf2653d 순서다. 미주 import는 기준에 이미 있다. 58차 0b02cbba와 독립이며, 실제 HWND 실행은 대기다.

앱 bin jueony-editor-native에 native-isolated-desktop-tests를 켠 뒤 위의 --ignored --exact 필터를 별도 폐기 프로세스로 실행한다. 초기 HWP 파일 바인딩과 별도 HWPX 파일 탭을 실제 경로·형식·탭 ID·원본 지문으로 대조한다. 승인과 결과 모달에서 각각 키보드 Tab 이동, 소유 창 비활성 및 새 탭 명령 차단을 확인한다. 승인 창은 Escape 취소와 Enter 수락을 각각 검증하고 결과는 선택한 한 문자만 표시한다. 이후 편집 포커스, 선택·리비전·dirty 상태, 양식별 원본 바이트가 유지되는지 대조한다.
