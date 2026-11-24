# N006 HWP 중첩 셀 읽기와 Win32 모달 종료 메시지

기준 e1215f1b. 이전 검사에서는 HWPX를 처리한 앱 창을 파괴하고 같은 스레드에서 HWP용 창을 만들었다. Window::drop의 DestroyWindow는 WM_DESTROY에서 PostQuitMessage를 호출한다. 새 검사에서 마지막 HWND를 제거한 뒤 실제 WM_QUIT을 큐에서 관찰했다. 두 형식을 동일 HWND에 순서대로 열어 앞 창의 종료 메시지가 다음 모달에 들어갈 가능성을 제거하자 HWP도 확인창과 결과를 표시했다. 제품 읽기 포트와 형식 정책은 그대로 유지했다.

합성 HWPX를 HWP로 저장한 뒤 두 파일을 별도 에디터로 재열었다. 격리 HWND의 실제 클릭 좌표로 고른 읽기 대상은 양형식에서 동일한 루트·부모 list와 자식 셀 주소였다. 해당 주소로 두 파일 모두 기존 읽기 엔진 포트에서 왼쪽 셀 문단을 얻었다. Win32 WM_COMMAND 1700에서 둘 다 위치 확인과 읽기 결과, 취소, 중간 업무·리비전 변경 거절, 원본 바이트 보존을 확인했다.

정식 255패치 엔진 14adbbf83c779371 오프라인 캐시로 build/rhwp-wrap/g098/build-n006-hwp.ps1을 실행했다. 폐기용 프로필에서 n006-hwp.exe native_n006_nested_cell_read n006_nested_read_rechecks_workspace_editor_and_cell --test-threads=1 --nocapture 2건 통과(n006-hwp-final.log). 합성 시료 이외의 HWP, 다단계/복합 중첩, 실제 한컴, 모델 및 편집은 미검증이다.
