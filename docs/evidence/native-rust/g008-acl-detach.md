# G008 읽기 거부 ACL에서 연결 해제

기준 `aa0e904784184dbd13570b4b7914ee85fbbed125`. 임시 프로필 및 합성 연결 루트 두 개를 생성한다. 현재 토큰의 SID를 조회해 대상 루트에만 비상속 읽기 데이터/목록 거부 ACE를 추가한다. 설정 포트의 목록 조회가 Windows `PermissionDenied`를 반환한 상태에서 연결을 해제한다. 새 프로세스가 같은 스냅샷을 열어 대상 연결 해제와 이웃 업무의 다른 경로 및 파일 목록을 확인한다.

해제 전후의 대상 ACL 출력과 해제 후 재시작 전후의 업무 스냅샷 바이트를 비교한다. 검사가 끝나면 합성 폴더에 추가한 거부 ACE를 제거해 초기 ACL과 양쪽 합성 파일의 바이트를 확인한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --lib detached_read_denied_root_preserves_acl_and_neighbor_across_restart
git diff --check
```

Windows ACL을 지원하는 임시 볼륨에서 실행한다. 파일별 ACL, 네트워크 공유, GUI 입력, 잠금 획득 이후 쓰기 장애는 이번 검사 범위 밖이다.

준비 엔진 51a97fdb577378f1의 오프라인 실행에서 1개 통과. 실제 거부 ACE와 PermissionDenied를 모두 확인했다.
