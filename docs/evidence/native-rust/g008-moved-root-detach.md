# G008 이동된 연결 루트의 해제 재시도

기준 `837c95c2850e6506caef52c67934fed1a50001be`, 준비 엔진 `51a97fdb577378f1`. 별도 테스트 프로세스의 격리 Win32 데스크톱과 임시 업무 프로필을 사용한다. 연결 후 원본 폴더를 이동하고, 업무 설정 파일의 쓰기 잠금을 유지한 채 해제한다. 작업이 실패했을 때 루트가 목록에 남고 스냅샷 바이트가 유지되는지 확인한다. 잠금을 풀고 같은 루트를 해제한 뒤 다른 프로세스에서 업무 스냅샷을 열어 현재 업무와 이웃 업무의 연결 상태를 확인한다. 이동된 원본과 이웃 업무 원본의 바이트를 비교한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native moved_folder_detach_retries_after_busy_settings
git diff --check
```

이 검사는 설정 잠금 경합과 이동 경로를 다룬다. Windows ACL에 의한 읽기 권한 차단과 잠금 획득 이후 저장 실패는 별도 재현이 남아 있다. 확인 버튼의 결과는 합성 프롬프트로 주입한다.
