# NR-16 N023 분할 문서 영역의 글꼴 팝업 앵커

기준은 `a239c796ead2779793f9af41c68e4dbcae9ce6e1`이다. 본문 글꼴 명령은 기존에 `GetCursorPos`의 화면 좌표를 그대로 넘겼다. 키보드로 명령을 열 때 포인터가 이웃 창이나 왼쪽 업무·오른쪽 채팅 영역에 남아 있으면, 메뉴의 소유 HWND는 맞더라도 메뉴가 현재 선택과 무관한 위치에서 열릴 수 있었다. 이 조건은 호출 경로에서 확인했다.

팝업마다 현재 활성 문서의 표시 쪽과 캐럿을 읽는다. 기존 페이지 배치의 확대율·스크롤·DPI를 사용해 앵커를 구하고 실제 소유 HWND에서 문서 영역의 화면 원점을 얻는다. 탭 줄·상태 표시줄을 제외한 문서 영역에서 캐럿을 볼 수 없으면 영역의 중앙을 사용한다. 표시할 문서 영역이 없으면 팝업을 열지 않고 기존 안내를 표시한다. 팝업의 소유 HWND와 선택 적용 전 탭·업무·파일 확인은 기존 경로를 사용한다.

96·144·192 가상 DPI, 확대된 A4, 두 패널 표시·오른쪽 접힘·양쪽 접힘에서 좌표를 문서 영역으로 왕복 변환했다. 화면 밖 선택과 상태 표시줄만 남는 높이도 검사했다. 실제 `page.rs`, `pointer.rs`, `workspace_layout.rs`를 포함한 Windows GNU 소형 실행 파일의 검사 11건이 통과했다. 준비 엔진 `2d33cc40da36477e`의 기존 오프라인 캐시를 사용했다.

지역 로그와 검사 스크립트는 `build/rhwp-wrap/n023-popup-a239c796`의 `geometry.log`, `typecheck-window.log`, `check.ps1`에 있다. 준비 엔진이 있는 작업트리에서 새 좌표 검사를 재현하는 Cargo 표적은 다음과 같다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native projects_visible_page_points_inside_the_split_document_body -- --nocapture
```

이번 차수에서는 전체 GUI를 링크하지 않았다. 실제 팝업 화면의 모니터 작업 영역 재배치, 탭을 전환하며 실제 메뉴를 열었을 때의 양형식 결과는 후속 검증이 필요하다.
