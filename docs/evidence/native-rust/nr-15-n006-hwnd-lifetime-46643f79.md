# NR-15/N006 실제 창 검수의 데스크톱 수명

55차 고정 기준 `46643f79f8f8a84d576b76190ff5e11fdc9086f0`. 래퍼의 양형식 캡션 표적은 통과했다. 기존 HWND 표적은 편집 루프 뒤의 G018 요약을 출력한 다음 `window_selection_read.rs:862`의 `WM_QUIT` 수신 단언에서 종료 101이었다. 종료 코드 기준으로 개별 HWND 사례의 통과를 집계하지 않는다.

`Window::drop`는 `dropping_window`를 설정해 `WM_DESTROY`가 큐에 `WM_QUIT`를 게시하지 않게 한다. 테스트는 검증된 `on_worker_desktop`로 각 경로에 별도 자식 프로세스·데스크톱 스레드·폐기 프로필을 사용한다. 종료에서 HWND가 실제 파괴됐는지와 남은 `WM_QUIT`가 없는지 검사하되 메시지를 제거하지 않는다.

- `window::window_selection_read::tests::native_n006_edits_positioned_caption_after_approval`는 G018 대조와 기존 위치별·꼬리 경로 20개 시료를 보존한다.
- `window::window_selection_read::tests::native_n006_edits_plain_hangul_top_caption_after_approval`는 평문 상단 한글의 독립 HWP·HWPX 시료 2개를 검사한다. 소유 주소·취소·보호·늦은 승인·리비전·Undo/Redo·재열기와 입력 바이트 단언을 공유한다.

각각 `--exact --test-threads=1 --nocapture`로 독립 실행한다. 55차 원래 stderr SHA-256은 `7c6ab006bad556c54135330bc45c7e27a359a0d67972ded3d3b109ae9706c807`이고 stdout은 `3ac52adefa0c0fa44b430968a26a3a624ff348e4cfb6e256d150529fe33b762c`다. 제품 코드는 변경하지 않았다. 이 후보는 `git diff --check`만 수행했고 Cargo·링크·실제 HWND는 검사 대기다.
