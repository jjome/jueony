# G006·R06 요청 중 채팅 전환과 늦은 응답

기준 `725395e14d0e083b0660f5aed023305e5c3c6ef2`. 별도 프로세스의 격리 Win32 창에서 N045 요청 승인, 합성 응답 표시, 저장 확인을 거친다. 합성 모델이 요청을 받은 뒤 응답을 대기시킨 상태에서 같은 업무의 다른 채팅 또는 이웃 업무로 전환하고, 전환 후 응답을 전달한다. 저장을 승인해도 캡처한 스냅샷 리비전이 오래되면 거절되는지 확인한다. 원래 채팅의 기존 교환, 다른 두 채팅, 문서 버전, 전환이 끝난 시점의 스냅샷 바이트를 대조한다. 전환이 없는 정상 저장과 저장 취소는 같은 검사에서 확인한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native native_response_history_requires_separate_save_confirmation
git diff --check
```

합성 어댑터는 외부 연결을 열지 않는다. 이 검사는 늦은 응답의 리비전 충돌을 다루며 디스크 I/O 실패와 외부 모델 호출을 포함하지 않는다.

격리 Win32 오프라인 표적 검사 1개 통과. 외부 네트워크와 실제 자격 증명을 사용하지 않았다.
