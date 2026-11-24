# 네이티브 집중 보기·부분 구역·사각형·책갈피 승인 통합

기준은 `3dc3f945`, 검증 제품은 `6cdb2cc929035ef5a9ee631127561ba0cae3d293`다. 문서 집중 보기 `b5ee8453`, 선택 구역 범위 용지 설정 `eed42eb4`, 직속 기본 사각형 렌더 `81adb578`, 내부 점 책갈피 승인 `12b6468f`를 전용 브랜치에 결합했다. 꼬리말·머리말 굵게 1587·1588을 유지하고, 집중 보기는 1589, 부분 구역 용지는 1590에 배정했다. 메뉴 ID 검사에 두 새 번호를 포함했다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 로컬 캐시를 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --release --all-targets --no-fail-fast --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target -- --test-threads=1
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

격리 Windows 시험은 위 기능 플래그로 빌드한 앱 테스트 바이너리에 필터별로 `--nocapture --test-threads=1`을 주어 실행했다. 기본 제외 Win32·WinHTTP 시험에는 `--ignored`를 추가했다. 비활성 데스크톱, 합성 파일, 필터별 임시 프로필을 사용했다.

일반 릴리스와 특성 테스트 바이너리 빌드가 통과했다. 격리 표적 33개에서 45건이 통과했다. 혼합 자료 판본 필터는 첫 실행에서 `JUEONY_PDFTOTEXT`가 빠져 준비 단계에서 중단됐다. 재실행 전 기존 Poppler 26.07.0의 실행 파일 SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`를 확인했다. `JUEONY_PDFTOTEXT`에 그 절대 경로를 넣고 Windows 런타임의 Poppler DLL 폴더를 이 프로세스의 `PATH`에 추가한 후, 동일 바이너리에서 해당 필터가 통과했다.

전체 오프라인 Cargo는 종료 코드 0이었다. 상위 타깃 54개에서 410건 통과, 0건 실패, 27건 기본 제외였다. 자식 프로세스가 출력한 테스트 결과는 중복 합산하지 않았다.

| 필터 | 검증 범위 |
| --- | --- |
| `native_document_focus_view_preserves_both_formats_and_restarts`, `native_chat_pane_width_keyboard_mouse_and_restart`, TSF 컨텍스트·기하 | HWP·HWPX 문서 집중 보기·재실행 복원, F6·Ctrl+Shift+F6, 뷰포트와 포커스, 작은 창의 패널 숨김·복귀 |
| `selected_section_range_menu_validates_cancels_and_saves_both_formats`, `all_section_page_setup_menu_cancels_and_saves_both_formats` | 양형식 구역 범위, 취소, Undo 및 저장·재열기 |
| `native_basic_rectangle_paints_owner_bounds_in_both_formats`, PNG·글상자·수식 유지 필터 | 같은 소유자의 양형식 사각형 채움·선·배경 실제 HWND 픽셀, 쪽 및 배율, 기존 개체 처리 |
| `native_agent_point_bookmark_approval`, `native_point_bookmark_edits_reject_stale_tab_selection_and_document_end` | 양형식 내부 합성 승인·취소, 소유/버전·캐럿·탭 확인, 같은 형식 사본과 저장·재열기·Undo |
| `native_linked_reference_refresh_dispatch`, `native_version_conflict_and_insufficient_evidence`, `native_question_reference_dispatch`, `native_folderless_reference_dispatch`, `native_institution_policy_guards_model_menu_dispatch` | 연결 자료 갱신·증거 소유권·임시 자료 승인·질문 검색, 합성 N045 |
| 모델 승인 큐, 채팅 기록 저장 확인, 승인 기록, 네 공급자 합성 WinHTTP, 구형 문서 보기/탭·각주/복구·표·머리말 필터 | 기존 흐름과 메뉴 ID 회귀 |

책갈피 명령은 내부 합성 호출에서 검증했다. 기존 네 공급자 합성 요청은 회귀 대상으로 실행했다. 실제 공급자·기관·계정, 물리 IME·스크린리더·멀티 모니터 DPI, 지원 밖 복합 사각형 스타일은 이번 실행 범위에서 제외했다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `integration-2009-release.log` | `45873e3e46b9dfb777d8689fd3808e860967ba5eaa439508a5bff77285da8be5` |
| `integration-2009-featured.log` | `964ef71d97ad6b55a22f01d1621988f6c2fb694c4014c802ba78ef137f4cf92e` |
| `integration-2009-first-win32-status.log` | `7755e1c44011f22c5bb5b86e1fd8631ad2eb5652fc4a4ac488d629bfcab2f9e0` |
| `integration-2009-win32-status.log` | `81e7aa7d991043d7cabcdcbe1d5094521ed58eefc1d2e05abbc11179791b94ba` |
| `integration-2009-pdf-win32-status.log` | `bbec92aa8071c8f5904b9aa2647904181537d6a43b0a24ee3abd4af19fd4a412` |
| `integration-2009-cargo-all.log` | `001f0a8ae210bdfa5994166e5ae9c600a62b2721c9dfc3e816866e8f702c187b` |
