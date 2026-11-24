# N006 Win32 중첩 셀 한 단어 바꾸기

기준 adf39eb1에서 내부 승인 후보 c8d6278c를 먼저 적용했다. 기존 읽기 ID 1700은 유지하고, 새 쓰기 명령은 전역 ID 1797을 쓴다. 사용자가 새 단어를 입력한 뒤 별도 확인창에서 파일·형식·업무·리비전·부모 셀 및 문단·대상 셀 문단과 전후 단어를 확인한다. 적용 직전 파일 경로·원본 지문·형식·활성 탭·업무/대화·문서 리비전·쪽·셀과 원문을 다시 대조한다.

공식 255패치 엔진 14adbbf83c779371의 기존 오프라인 캐시 및 Rust 1.93.1 GNU로 build/rhwp-wrap/g098/build-n006-word-menu.ps1을 실행했다. 폐기용 프로필에서 n006-word-menu.exe n006_approved_word native_n006_nested_cell_read document_menu::tests --test-threads=1 --nocapture 3건 통과(n006-word-menu-final.log). 실제 HWND의 두 다이얼로그를 사용해 HWP/HWPX 승인·취소·업무 변경 거절·사본 재열기·원본·Undo 한 번과 기존 읽기 1700 회귀를 확인했다. 별도 내부 검사에서는 다른 셀 거절과 원본 인코딩 바이트 복원을 확인했다. 모델과 실제 한컴 2024, 확인 중 외부 파일 변경을 강제로 주입하는 시험은 별도다.
