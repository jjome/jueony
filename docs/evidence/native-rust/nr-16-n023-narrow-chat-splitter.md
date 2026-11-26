# N023 좁은 창의 AI 구분선 캡처

기준 `6f596be64a6a26f061cae79bdc89876cdb8a145f` 및 공식 257패치. 기존 캐럿·스타일·글꼴 시험의 96/144/192 DPI 대입 방식을 사용한다.

양쪽 패널을 요청한 상태에서 AI 구분선을 끌다가 창 폭이 우측 패널의 표시 한계 아래로 줄면 기존 레이아웃은 구분선을 숨기고 키보드 초점을 문서에 반환한다. 진행 중인 캡처와 임시 너비가 남아 있으면 숨은 구분선이 이후 마우스 입력을 받고 늦은 버튼 해제로 임시 너비를 저장할 수 있다. 숨김 분기에서 임시 너비를 원래 값으로 돌리고 캡처를 해제한다. 기존 요청 상태와 F6/Escape 조작을 사용해 창을 넓히면 기존 너비의 패널이 다시 표시된다.

합성 HWND 표적은 세 DPI에서 왼쪽 영역 유지, 우측 표시·숨김, 캡처 해제와 문서 포커스, 늦은 버튼 해제 후 설정 파일, 창 복구 후 F6/Escape와 문서 리비전을 확인한다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native n023_narrow_dpi_releases_hidden_chat_splitter_capture -- --test-threads=1 --nocapture
```

소스와 시험을 준비했으며 `git diff --check`를 통과했다. 컴파일과 HWND 실행은 23차·릴리스 링크 이후 슬롯에서 수행한다. 물리 모니터 이동은 검증 범위 밖이다.

24차 `7bf809780`의 HWND 실행은 채팅 메뉴 뒤 구분선 컨트롤이 생성되지 않아 DPI 반복 전에 실패했다. 보기 저장소만 폐기 프로필로 열면 채팅 메뉴의 업무 세션이 같은 프로필을 쓴다는 보장이 없다. 후속 시험은 기존 너비 시험과 같은 스레드별 폐기 프로필을 지정한 뒤, 메뉴가 쓰는 세션 경로로 합성 활성 채팅을 먼저 확인한다. 컨트롤 생성 실패에는 채팅, 보기 상태, 제품 안내, 창 폭, DPI 및 입력 잠금 상태가 출력된다. 후속 소스의 HWND 재실행은 다음 슬롯 대기 중이다.
