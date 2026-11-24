# NR-16 G014 업무 대화상자 목록 높이

기준 `5cf1225d8aca62a5e3a62ba875397a9b652552ef`.

업무 대화상자의 오른쪽 채팅 목록과 현재 업무의 연결 폴더 목록 사이를 마우스로 드래그하거나, 구분선에 포커스를 준 뒤 위/아래 방향키와 Home/End로 조절한다. 높이는 대화상자 단위로 유지하고 다음에 열면 기본 비율을 적용한다. 네이티브 대화상자에 분할 높이 저장 계약이나 새 프로필 필드를 추가하지 않았다. 아래 목록은 기존에 연결된 루트만 표시한다. 폴더 연결·해제 및 하위 탐색은 기존 연결 폴더 대화상자에서 수행한다.

## 재현

준비된 Windows Rust GNU 도구와 고정 rhwp 소스를 사용한다. 아래 테스트는 별도 프로세스의 전용 Win32 데스크톱과 임시 프로필·폴더를 생성한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native workspace_dialog::tests
git diff --check
```

합성 업무 두 개에서 활성 업무의 채팅 25개와 연결 루트 24개를 확인한다. Win32 메시지로 구분선 캡처·드래그, Home, 최소 창 크기 재배치, DPI 알림에 따른 재배치를 실행한다. 두 목록의 선택 행, 스크롤 위치, 구분선 포커스, 다시 열었을 때 기본 비율을 검사한다. 원본 24개와 업무 스냅샷을 바이트 단위로 대조한다. 별도 프로필에서는 채팅 한 개와 빈 연결 폴더 목록의 높이 제한을 확인한다.

검사 결과는 2개 통과, 4개 기존 대화형 검사 제외다. DPI 알림은 현재 창 DPI를 사용하는 합성 메시지다. 물리 모니터 전환, 물리 마우스, 스크린리더 검수 및 설치 패키지 빌드는 범위 밖이다.
