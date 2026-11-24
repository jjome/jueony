# NR-15 / G022 선택 수식 정보 키

기준 `b3d0c0a6`의 기존 Win32 수식 선택과 읽기 전용 **선택 수식 정보** 모달을 수정 키 없는 `P`로 연다. 현재 문서 버전과 페이지의 본문 수식 주소를 확인한 뒤 기존 메뉴 명령으로 전달한다. PNG와 수식 중 정확히 한 선택 경로가 유효해야 한다. 본문 범위와 선택 없음, 표 셀 안의 수식, 조합 중 입력은 기존 경로에 남는다. 다중 개체 선택 기능은 이 경로의 지원 범위 밖이다.

TSF 및 찾기 창이 계속 우선한다. 수식 모달은 읽기 전용 스크립트와 조판 경계를 그대로 표시한다. 그림 속성과 수정 키의 기존 매핑은 유지한다.

```powershell
& 'build/rhwp-wrap/nr15-g022-equation/harness.exe' --test-threads=1 --nocapture native_equation_inspector native_selected_png_resize_modal pdf_export_requires_both_shortcut_modifiers win32_menu_ids_match_only_genuine_menu_commands
git diff --check
```

기존 Windows GNU 고정 엔진 캐시로 빌드한 격리 Win32 테스트 4건이 통과했다. HWP/HWPX에서 실제 HWND 수식 강조, 두 수식 중 클릭한 소유자, 속성 모달의 원문·조판 크기, 읽기 전용 입력 차단, 닫기 후 포커스·캐럿, 같은 형식 재열기와 원본 바이트를 확인했다. 지원 밖 표 셀, 활성 TSF 조합, 반복 키, 미선택 상태를 확인했다. 미선택 본문에서는 `p`가 입력되고 Undo로 지워졌다. 기존 두 PNG 속성 회귀도 통과했다.

실제 한글 앱과 물리 한국어 IME 입력은 미실행이다. 전체 실행 로그는 `build/rhwp-wrap/nr15-g022-equation/verification.txt`에 있다.
