# G007 연결 폴더 계층 Win32 회귀

기준 `a9741abaf109d03f29804e6949d8295a74478a87`. 합성 루트 두 개에서 동명 하위 폴더와 파일, 형제 폴더, 하위·상위·루트 이동, 다른 루트 선택, 중복 연결, 이동된 루트, 취소/확인 후 연결 해제를 Win32 대화상자로 확인한다. 연결 해제 후에도 각 원본의 바이트를 비교한다. 별도 테스트 프로세스가 같은 합성 업무 스냅샷을 열고 업무 전환 후 분할 창의 루트 개수를 확인한다. G014 높이 수명과 제품 코드는 이 변경의 범위 밖이다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native workspace_dialog::tests
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features workspace-reparse-tests --lib junctions_and_symlinks_cannot_redirect_a_folder_listing -- --ignored
git diff --check
```

분할 창은 현재 업무의 루트 목록을 표시한다. 하위 탐색은 연결 폴더 대화상자에 속하며 다시 열면 루트부터 시작한다. 일반 로컬 디렉터리와 파일이 지원 범위다. reparse 항목은 목록에서 건너뛰고, 명시적으로 접근하거나 루트로 연결하면 거절한다. 기존 junction 차단 테스트는 1개 통과했다. 디렉터리 symlink는 OS 권한이 있는 경우에만 같은 테스트에서 확인하며, 이번 출력으로는 해당 분기 실행 여부를 구분할 수 없다. 이 라이브러리 검사는 준비 엔진 교체 전 캐시(1bf746d86ab660f6)에서 실행했다. Win32 대화상자 재검사는 지정 준비 엔진 51a97fdb577378f1을 사용한다. 물리 입력, 네트워크 공유, 외부 파일을 여는 동작은 이 검사의 범위 밖이다.
