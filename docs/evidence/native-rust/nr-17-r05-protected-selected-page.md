# NR-17 R05 · 보호 문서에서 한 쪽 선택

기준 7e92981e3. 보호 Open의 텍스트 미리보기 선택에 1부터 시작하는 쪽 번호(기본 1)를 추가했다. 빈 값, 0, 음수, 소수, 오버플로 등은 암호 모달에서 거절한다. 정수는 한 번의 복호화 뒤 실제 문서 쪽 수와 대조한다. 범위 초과 시 편집 문서 및 미리보기 창을 만들지 않고 범위 안내만 표시한다.

승인한 쪽의 가로 텍스트만 기존 전용 HWND 표면에 그린다. 제목에 선택 쪽을 표시하며, 파일 ID와 지문은 투영 후와 화면을 다시 그릴 때 검증한다. 기존 편집·저장·복구·클립보드·AI 경로를 호출하지 않는다. 암호 버퍼는 화면 표시 전에 폐기한다.

Windows GNU 소형 래퍼 표적 rhwp::protected_selected_page_projects_only_requested_body_in_both_formats 1건 통과. 합성 2쪽 HWP/HWPX에서 첫째와 둘째 쪽의 본문이 서로 섞이지 않으며 3쪽 및 최대 정수 초과 요청을 거절함을 확인했다. 잘못된 암호에서는 쪽 범위를 반환하지 않는다.

통합 HWND 정확 필터

- window::window_tabs_test::window_protected_open_test::native_protected_selected_page_hwp
- window::window_tabs_test::window_protected_open_test::native_protected_selected_page_hwpx

두 필터는 실제 Open에서 범위 초과 안내, 2쪽 제목 및 GDI 영수증, 닫기, 같은 바이트의 다른 파일 ID로 교체한 뒤 다시 그리기 거절, 원본·기존 탭·Undo·복구 기록 보존을 검사하도록 구성했다. 기존 두 1쪽 필터도 유지했다. 새 GUI 링크 및 HWND 실행은 이 차수에서 하지 않았다.
래퍼·네이티브 라이브러리·격리 Win32 및 파일 흐름 메타데이터 검사 종료 0. 재현 build/r05-protected-selected/wrapper.ps1 및 type.ps1 -Metadata. 원시 로그 SHA-256 wrapper.log bd48f9c50fc8b1be7fad23650141f3eb4600b24a0d9102408a35bb40007ec37d, type.log e4ff23a36f6938628a4a3762bd26ba90106a5e59f7a0ea2f97a2572663071724.
