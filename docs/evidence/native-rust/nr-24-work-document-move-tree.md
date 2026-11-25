# NR-24 업무 트리 문서 이동

기준 `4997bbe4db12229e4df4c8ee47f2e3144a6b7da7`. 업무 트리의 문서 행 우클릭 메뉴에 **폴더로 이동…**을 연결했다. 실제 Windows 폴더 선택창을 취소하면 아무 이동도 하지 않는다. 선택을 확정하면 업무 리비전·행·파일 ID를 다시 검사하고, 같은 작업 루트의 확인된 실제 디렉터리만 받는다. 작업 루트 자체와 하위 폴더 사이도 동일한 보호 검사를 거친다.

기존 이동 서비스의 무덮어쓰기와 양쪽 보호 및 신원 검사를 적용한다. 열린 문서가 한 탭이면 이름 변경의 파일 바인딩 갱신을 재사용한다. 같은 문서 경로를 여러 탭에서 열었으면 이동을 거절한다. 성공하면 트리를 다시 읽고 도착 폴더까지 펼쳐 옮긴 문서를 선택한다.

격리 Win32 하니스는 실제 소유 Shell 폴더 선택창과 트리 HWND를 사용한다. 하니스는 마우스 우클릭 대신 명령 진입점을 호출하며 팝업 상태는 별도 표적으로 확인한다. 합성 HWP/HWPX의 취소, 외부·동명·보호·중복 탭 거절, 루트와 중첩 폴더 사이 이동, 활성·백그라운드 탭의 선택·미저장 상태·Undo/Redo·Git ID·새 경로 저장 후 재열기를 확인한다.

```powershell
cargo test --offline -j 1 -p jueony-editor-native --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests nr24_move_work_tree_picker
cargo test --offline -j 1 -p jueony-editor-native --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_popup_displays_inherited
```

작업트리에서는 고정 오프라인 캐시를 사용하는 직접 Rust 빌드와 `menu.exe <필터> --test-threads=1 --nocapture`로 실행했다. 새 양형식 이동, 팝업, 기존 열린 탭 이름 변경의 총 3개 표적이 통과했다. 바이너리에 라이브러리 서비스 필터를 추가로 적용한 결과는 0건이었고, 별도 서비스 실행으로 집계하지 않았다. 목적지 보호는 선택창에서 확인을 누르기 전에 설정된 상태로 시험했다. 로그는 `build/nr24-move-tree/build.log`와 `build/nr24-move-tree/menu.log`에 있다. 설치 사용자 환경, 실제 마우스 우클릭, 전체 Cargo는 미실행이다.
