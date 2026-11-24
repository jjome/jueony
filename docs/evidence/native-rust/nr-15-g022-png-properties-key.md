# NR-15 / G022 선택 PNG 속성 키

기준은 `86798a66`이다. Win32 본문에서 현재 페이지에 투영된 직속 인라인 PNG 하나가 선택되고 편집 창에 포커스가 있을 때, 수정 키 없는 `P`가 기존 그림 크기 속성 명령을 연다. HWP/HWPX 모두 메뉴와 같은 속성창과 편집·Undo 경로를 사용한다. 복수 개체가 있는 문서에서는 현재 그림 주소만 적용한다. 이 창에는 다중 개체 선택이 없다.

찾기 창과 TSF가 메시지를 먼저 처리한다. 활성 조합, 모달, 반복, Alt 문맥, Ctrl 또는 Shift 입력을 따로 확인한다. 반복 키는 선택 상태에서만 소비하고 속성창을 추가로 열지 않는다. 속성 키를 번역 전에 처리하므로 속성창을 연 `P`가 본문 `WM_CHAR`로 전달되지 않는다. 본문과 수식 선택에서는 기존 경로로 넘긴다. `Ctrl+N`은 새 문서, `Ctrl+P`는 인쇄로 유지한다. `Ctrl+N,K`는 Win32 후보에 추가하지 않았다.

```powershell
& 'build/rhwp-wrap/nr15-g022-exact/harness.exe' --test-threads=1 --nocapture native_selected_png_resize_modal native_equation_inspector pdf_export_requires_both_shortcut_modifiers win32_menu_ids_match_only_genuine_menu_commands
```

Windows GNU의 기존 고정 엔진 산출물과 `rustc --test`를 사용했다. 준비 매니페스트 소스 ID `51a97fdb577378f1`와 254개 패치 해시가 기준과 일치했다. 격리 Win32에서 **4건 통과, 실패 0건**이었다. PNG 두 개가 있는 HWP/HWPX 각각에서 포인터 선택, 조합 중 거절, 반복 및 Alt 경계, 속성창 취소와 창 포커스 복귀, 키를 통한 승인, 같은 형식 재열기, 선택 그림 경계와 이웃 PNG 크기, Undo 한 번 및 원본 바이트를 확인했다. 수식 선택은 동일 키로 속성창이 열리지 않았다.

실제 한글 앱, 물리 한국어 키보드 입력, 부유·중첩 그림과 다른 개체의 속성 키는 미검증이다. 전체 로그는 `build/rhwp-wrap/nr15-g022-exact/verification.txt`에 있다.
