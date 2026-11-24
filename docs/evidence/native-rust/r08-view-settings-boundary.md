# R08 보기 설정 저장 경계

기준 `ed408191e9856f8cebb44af3d5c635f0199f882c`. G025 문서 보기 값은 `ViewPreferencesStore::open_document`가 업무 ID와 정규 문서 경로로 분리한 스냅샷에서 소유한다. G034 시작 보기와 백업 가져오기는 사용자 프로필의 `view-preferences.json`과 리비전 확인을 사용한다. 백업은 시작 보기만 포함한다. G111 문서 집중 보기 및 채팅 패널 표시 여부는 같은 사용자 프로필의 별도 `chat-pane-view-v1.txt`가 소유한다. 이 파일은 원자적 교체를 사용하며 문서 보기 포트와 같은 리비전 비교는 없다. G013 너비 수명도 별도 파일이다.

Windows에서 합성 프로필을 두 프로세스로 연다. 새 프로세스가 전역 및 한 업무의 문서 보기를 갱신한다. 이전 프로세스의 문서 저장과 전역 가져오기는 충돌로 거절된다. Windows 삭제 공유를 허용하지 않은 대상 파일 핸들로 교체 실패를 유도한다. 지원 범위를 넘는 문서 스냅샷 버전은 거절되며 해당 바이트, 이웃 업무의 같은 문서 보기와 합성 원본을 보호하는지 대조한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --lib a_separate_process_saves_and_an_older_generation_cannot_overwrite_it
git diff --check
```

실제 Windows 파일 공유 제한을 사용한다. ACL 거부, GUI 포커스, G111 패널 파일의 동시 기록과 Undo·복구는 범위 밖이다.

Windows 오프라인 표적 검사 1개와 그 자식 프로세스 1개가 통과했다.
