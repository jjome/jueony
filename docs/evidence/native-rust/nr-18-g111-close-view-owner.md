# G111 문서별 배율 저장과 탭 닫기 소유자

기준 `8af124660c35ed7529abc48a21741f1e6d49e7ce` 및 공식 257패치. 기존 G111 근거에는 집중 보기와 문서별 시작 배율, 스타일 입력창의 소유 HWND와 모달 중 탭 명령 차단이 포함되어 있다. 이번 후보는 문서별 보기 저장의 업무 소유 검사만 보강한다.

기존 닫기 경로는 탭 교체 직전에 현재 보기를 이전 업무의 바인딩에 저장한다. 업무가 이미 바뀌었을 때는 기존 사각형 선택 경로만 이 저장을 막았다. 같은 보호를 일반 문서 보기에도 적용한다. 이전 업무의 정상적인 저장 배율은 다시 그 업무에서 문서를 열 때 복원된다. 프로필 스키마나 기존 스타일 대화상자에는 변경이 없다.

합성 HWND 표적 `g111_tab_close_does_not_publish_zoom_after_a_workspace_switch`는 경로가 다르고 이름과 바이트가 같은 두 HWPX를 연다. 업무 전환 뒤 실제 닫기 메뉴가 이전·현재 업무의 보기 기록을 덮어쓰지 않는지, 원래 업무에서 다시 열면 배율이 복원되고 같은 소유자로 닫으면 저장되는지 비교한다. 남은 탭의 경로와 두 문서 원본도 대조한다.

릴리스 및 19차 링크 이후 아래 표적을 실행한다. 현재는 `git diff --check`만 통과했으며 컴파일 및 HWND 실행은 미검증이다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native g111_tab_close_does_not_publish_zoom_after_a_workspace_switch -- --test-threads=1 --nocapture
```
