# G014 업무 창의 연결 루트 하위 폴더

기준 `57d8006c00e8b16fb3ef9f41297d2090a333b1fd`. 업무 창에서 연결 루트 행을 선택한 후 **폴더 펼치기/접기** 버튼을 사용한다. 키보드로 목록과 버튼에 이동해 같은 동작을 할 수 있다. 한 번에 루트 하나의 직속 디렉터리만 기존 읽기 전용 목록 포트로 표시한다. 행의 연결 ID를 현재 업무에서 다시 조회하며, 업무 목록을 갱신하거나 전환하면 펼침을 초기화한다. 더 깊은 탐색과 연결 관리는 기존 대화상자에 있다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native workspace_dialog::tests
git diff --check
```

격리 Win32 회귀는 루트 두 개를 번갈아 펼치기, 접기, 기본 높이 재열기, 빈 목록, 구분선 드래그·Home, 작은 창 및 현재 DPI 합성 알림을 포함한다. 토글 버튼은 네이티브 버튼 활성화 메시지로 검증한다. 임시 원본 파일과 업무 스냅샷의 바이트를 비교한다. 업무 전환 중 열린 하위 행의 폐기는 코드 경로로 확인했다. 물리 입력, 스크린리더 및 실제 모니터 전환은 미검증이다.

최종 실행은 5개 통과, 기존 대화형 검사 2개 제외. 동일 이름 루트 조합과 물리 키보드 활성화는 별도 회귀가 남아 있다.
