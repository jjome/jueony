# NR-16 N023 분할 문서 영역의 글꼴 팝업 앵커

기준은 `a239c796ead2779793f9af41c68e4dbcae9ce6e1`이다. 본문 글꼴 명령은 기존에 `GetCursorPos`의 화면 좌표를 그대로 넘겼다. 키보드로 명령을 열 때 포인터가 이웃 창이나 왼쪽 업무·오른쪽 채팅 영역에 남아 있으면, 메뉴의 소유 HWND는 맞더라도 메뉴가 현재 선택과 무관한 위치에서 열릴 수 있었다. 이 조건은 호출 경로에서 확인했다.

팝업마다 현재 활성 문서의 표시 쪽과 캐럿을 읽는다. 기존 페이지 배치의 확대율·스크롤·DPI를 사용해 앵커를 구하고 실제 소유 HWND에서 문서 영역의 화면 원점을 얻는다. 탭 줄·상태 표시줄을 제외한 문서 영역에서 캐럿을 볼 수 없으면 영역의 중앙을 사용한다. 표시할 문서 영역이 없으면 팝업을 열지 않고 기존 안내를 표시한다. 팝업의 소유 HWND와 선택 적용 전 탭·업무·파일 확인은 기존 경로를 사용한다.

96·144·192 가상 DPI, 확대된 A4, 두 패널 표시·오른쪽 접힘·양쪽 접힘에서 좌표를 문서 영역으로 왕복 변환했다. 화면 밖 선택과 상태 표시줄만 남는 높이도 검사했다. 실제 `page.rs`, `pointer.rs`, `workspace_layout.rs`를 포함한 Windows GNU 소형 실행 파일의 검사 11건이 통과했다. 준비 엔진 `2d33cc40da36477e`의 기존 오프라인 캐시를 사용했다.

지역 로그와 검사 스크립트는 `build/rhwp-wrap/n023-popup-a239c796`의 `geometry.log`, `typecheck-window.log`, `check.ps1`에 있다. 준비 엔진이 있는 작업트리에서 새 좌표 검사를 재현하는 Cargo 표적은 다음과 같다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native projects_visible_page_points_inside_the_split_document_body -- --nocapture
```

이번 차수에서는 전체 GUI를 링크하지 않았다. 실제 팝업 화면의 모니터 작업 영역 재배치, 탭을 전환하며 실제 메뉴를 열었을 때의 양형식 결과는 후속 검증이 필요하다.

## 125차 최신 글꼴 표시 옵션 재배치

글꼴 선언 목록을 연 동안 창 위치나 DPI가 바뀌면, 이어서 열린 최근 글꼴 표시 옵션은 앞선 팝업의 좌표를 사용했다. 두 번째 팝업을 열기 직전에 기존 문서 앵커 계산을 다시 호출하게 바꿨다.

정규 259의 격리 HWND 실기에서 HWP는 144→125, HWPX는 192→96 DPI 전환 메시지를 첫 팝업에 보냈다. 창을 실제로 이동하고 너비를 560px로 좁혔다. 두 번째 팝업의 소유 HWND와 좌표가 현재 문서 영역 계산과 같고 첫 팝업 좌표와 다른지 확인했다. 취소 후 탭·선택·리비전·미저장 상태·원본 파일 바이트가 유지됐다.

`window::window_body_font::tests::n023_recent_font_options_reanchor_after_resize_during_declarations`는 부모·자식 각각 실제 1건, 종료 0이었다. 기준 `5630d6fe848bf1d14e7100a7f36bf9d8d5cc47d3`, 후보 `18da69754e0fae1cd9ca44f8172c1c90f01ac5cc`. 적용한 앱 소스는 실행에 사용한 봉인 소스와 줄바꿈 정규화 후 일치했다. 봉인 EXE SHA-256 `37308c7952f445b995b4bb5a9696b98c792245478702589d3e5c56df85c15896`, `actual/results.json` SHA-256 `2c41d46b20b429a0474bc744e6dfba16b5bff9339a5a5f7d6801743165eda8e9`.

원시 결과는 격리 작업 트리 `build/nr26/batch125-runtime/n023`에 있다. 두 팝업 사이의 Windows DPI 메시지 처리를 검증했다. 물리 모니터 전환과 독립 한글 비교는 남아 있다.

## 147차 좁은 창에서 글꼴 옵션의 키보드 적용

정규 263의 실제 Win32 팝업에서 창을 좁히고 두 팝업 사이에 DPI 변경 메시지를 보냈다. HWP·HWPX에서 키보드로 최근 글꼴 표시 개수를 두 개로 바꾸고, 숨김을 적용하고, 다음 변경을 취소했다. 숨김 상태에서 다른 라틴 글꼴 선언을 골라 현재 유니코드 범위에만 적용했다. 문서 개정 한 번, 원래 탭·선택과 이웃 글꼴 슬롯, 재열기 사본과 원본 바이트, 설정 다시 읽기를 대조했다.

지정 표적 `n023_narrow_font_options_and_declarations_accept_keyboard_input_in_both_formats`의 부모·격리 자식 모두 실제 1건, 종료 0이었다. 앱 시험 파일을 동결 소스와 대조했다. 봉인 EXE SHA-256 `9ae76b602f23d820e43bf435281f56ae1ded76c9b25c3295804f77477254feb9`, 원시 `build/nr26/preserved-batch147/n023/actual/results.json` SHA-256 `50598a882a66f2495482b41c054cc41c8960292f090a351669ba5a0b0951d405`. 실모니터 전환과 독립 한글 비교는 별도다.
