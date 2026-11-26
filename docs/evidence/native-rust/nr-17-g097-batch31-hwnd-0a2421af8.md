# NR-17 G097 공식 257 겹침 HWP 원본 보호

31차 소스 0a2421af8의 isolated-app-tests.exe SHA256 F27F54EC1568F746F84AB60FFF6AEA0425C9185FFE2DC3B3DC186816BF7D9C63. 합성 multiline.hwp SHA256 7EFC35816157338223AC3A7E2A0DF61A572E56A55AFFBF47F3010F845E6AB524를 대조하고 쓰기 가능한 폐기 복사본을 G097_SYNTHETIC_HWP에 지정했다. 지정 EXE, 합성 기준 파일 및 폐기 입력 복사본의 전후 지문이 같았다. TEMP, TMP, APPDATA, LOCALAPPDATA는 독립 폴더를 사용했다.

window::window_tabs_test::g097_hwp_overlap_save_failures_preserve_files_and_live_history --exact --ignored --test-threads=1 --nocapture 종료 0, 1개 통과, 1.11초. 잠긴 원본의 일반 저장은 PermissionDenied로 거절됐다. 같은 바이트의 다른 파일 ID로 원본을 교체했을 때 ExternalChange, 기존 대상에는 TargetExists, 없는 폴더에는 NotFound를 확인했다. 원본과 기존 대상의 바이트·ID, 미생성 출력, 열린 탭·개정·캐럿·선택·표 조판 및 Undo/Redo가 유지됐다. 새 사본 재열기도 표적에 포함됐다.

독립 작업 경로 build/g097-batch31-hwnd의 run-hwnd.ps1과 approved-hwnd 아래 명령·stdout·stderr·종료 상태를 보관했다. 새 링크 및 제품 소스 변경은 없었다. 과거에 좌표 손상이 발생한 별도 반례는 이 합성 시료 실행으로 재현하거나 검증하지 않았다.
