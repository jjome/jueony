# R06 오래된 비활성 채팅 이름 변경의 저장 거절

기준 `9efc550d98d41ecabf23e64c9c6795ff9807674a`. 같은 임시 업무 스냅샷을 두 저장 핸들로 연다. A의 Win32 업무 창이 초기 목록을 읽은 뒤 B가 활성 채팅에 합성 질문·답변을 추가한다. 이전 상태를 가진 A에서 비활성 채팅의 이름을 변경한다. 목록의 원래 이름, 저장 충돌 안내, 이름 변경 버튼 포커스, A의 메모리 상태와 B가 저장한 스냅샷 바이트를 비교한다. 새 프로세스에서 최신 메시지가 원래 활성 채팅에만 남고 각 업무의 채팅 이름과 활성 선택이 유지되는지 확인한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native workspace_dialog::tests
git diff --check
```

쓰기는 같은 프로세스의 독립적인 저장 핸들이 담당하고, 복원은 별도 프로세스가 담당한다. 모델 제공자 호출, 동시 물리 입력과 두 편집기 창 동시 조작은 범위 밖이다.

최종 오프라인 실행은 5개 통과, 기존 대화형 검사 2개 제외. G006·G014와 연결 폴더 탐색·해제 검사가 함께 통과했다.
