# N023 큰 DPI·좁은 창에서 문단 스타일 팝업

기준 `b19a59daf2581a46584170e45ef38f94eb77e24c`. 폐기 프로필과 독립 데스크톱의 실제 HWND에서 기존 문단 스타일 메뉴를 호출한다. 기존 N023 시험 전용 DPI 조회로 96/144/192 DPI를 시뮬레이션하고 합성 WM_DPICHANGED 제안 사각형으로 창을 좁힌다. 창 클라이언트의 오른쪽 아래 점을 ClientToScreen으로 화면 픽셀에 변환한다. 실제 사용자 커서를 움직이지 않고 해당 테스트 화면 점을 기존 스타일 앵커 주입점으로 넣는다.

실제 Win32 TrackPopupMenu 직전의 HWND와 화면 픽셀을 기록한다. 팝업이 열린 동안 해당 UI 스레드의 가시 메뉴 윈도우를 찾고 운영체제 작업 영역 안의 실제 사각형을 확인한 뒤 EndMenu로 취소한다. 활성 탭, 본문 서식 대상, 리비전과 원본 파일을 대조한다. 점은 화면 픽셀이므로 앱에서 DPI 변환을 다시 적용하지 않는다. 팝업의 최종 방향, 화면 가장자리 재배치와 배율별 크기는 운영체제 정책에 속한다. 시험 전용 DPI 조회는 OS의 모니터 DPI를 바꾸지 않으므로 물리 다중 모니터 이동이나 OS의 실제 배율별 메뉴 텍스트 크기는 검증 대상이 아니다.

동등한 Cargo 표적은 고정 엔진을 준비한 Windows 작업트리에서 실행한다. 검증에는 기존 오프라인 rlib를 재사용한 `build/n023-dpi-style-popup/link-window.ps1`과 폐기 프로필을 만드는 `run-window.ps1`을 사용한다.

```powershell
cargo test --offline -j 1 --release --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- window::window_tabs_test::n023_style_popup_uses_the_screen_anchor_in_a_narrow_hwnd --exact --nocapture --test-threads=1
```

실행 결과는 1 통과, 0 실패, 종료 코드 0이다. 링크 시작 시 가용 메모리는 3,401,140 KiB였다. 초기 시험은 본문 선택 없이 메뉴를 호출해 팝업에 진입하지 않았다. 최종 시험은 메뉴 호출 전에 실제 본문 선택을 확보한다.

| 시뮬레이션 DPI | 실제 창 폭 | 활성 파일 |
| --- | ---: | --- |
| 96 | 1040 px | HWPX |
| 144 | 640 px | HWPX |
| 192 | 560 px | HWP |
| 96 복원 | 1040 px | HWPX |

네 실행 모두 화면 앵커 (2546, 1378)를 소유 HWND와 함께 그대로 넘겼다. OS가 표시한 메뉴의 사각형은 (2384, 910)–(2560, 1378)이었다. 취소 이후 활성 탭, 서식 범위, 리비전, 원본 바이트가 유지됐다. 이 시험에서 제품 수정이 필요한 배율 또는 클리핑 오류는 재현되지 않았다. 원시 실행 기록은 `build/n023-dpi-style-popup/Dpi-run.log`, 종료 코드는 `Dpi-exit.log`에 있다.
