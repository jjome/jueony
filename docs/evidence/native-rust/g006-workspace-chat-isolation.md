# G006 업무별 채팅 생성·전환·이름 변경

기준 `336f26e567ff9c9c503aa5828f59b8c91ff5f64b`. 기존 업무 대화상자의 Win32 검사를 별도 프로세스와 격리 데스크톱에서 실행한다. 동명 업무 두 개에 각각 채팅 두 개와 구분 가능한 합성 질문·답변을 저장한다. 업무 전환, 새 채팅 생성, 이전 채팅 전환, 비활성 채팅 이름 변경을 수행하고 두 업무의 활성 채팅을 다시 확인한다.

새 프로세스가 같은 임시 스냅샷을 열어 각 채팅의 질문·답변, 이름, 활성 상태와 새 채팅의 빈 대화를 확인한다. 공백 이름 입력을 거절한 뒤 이름 입력란의 편집을 제출하지 않고 닫는다. 이 과정 전후의 스냅샷을 바이트 단위로 비교한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native workspace_dialog::tests
git diff --check
```

질문·답변 저장 포트에 합성 교환을 넣는다. 모델 호출, 실행 중 응답의 업무 전환, 별도 실행 로그 및 쓰기 장애 주입은 이 검사의 범위 밖이다.

준비 엔진 51a97fdb577378f1에서 5개 통과, 2개 기존 대화형 검사 제외. G007, G008, G014 회귀 포함.
