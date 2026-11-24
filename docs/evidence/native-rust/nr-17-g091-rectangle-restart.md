# G091 스키마 3 Rectangle 복구

기준 `a9741abaf109d03f29804e6949d8295a74478a87`. 준비 엔진 `51a97fdb577378f1`과 기존 Windows GNU 오프라인 캐시를 재사용했다.

`object-stories.hwp`와 `object-stories.hwpx`의 SHA-256은 각각 `7cedf264bce723ef0f05f54b9ad48111fd26767e5a0699592e58c830db536d44`와 `64b0ab3153b75aad5509a4ec3117cb0d9afb231f7fb437a1fdd50aeebdb2415d`다. 회전 대조 시료는 HWPX의 Rectangle 회전값만 15로 바꿔 테스트에서 생성한다.

부모 테스트는 각 형식의 격리 데스크톱 자식이 미저장 본문과 글상자 선택을 스키마 3에 게시한 뒤 PID를 기록할 때까지 기다린다. 해당 자식만 강제 종료하고 별도 프로세스로 시작 복구를 실행한다. 선택 복원은 실제 속성 대화상자의 UTF-16 정·역방향 위치로 비교한다. 원본 바이트, Undo 이력, 업무 디렉터리 분리, 틀린 앵커 및 회전 Rectangle의 선택 거절을 검사한다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$cargoArgs = @('test','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/g101/target')
cargo @cargoArgs --features native-isolated-desktop-tests --bin jueony-editor-native --no-run
cargo @cargoArgs --lib recovery_store::tests -- --nocapture
```

Win32 실행은 위 빌드가 출력한 테스트 EXE에 `draft_text_box_roundtrips_only_the_verified_dirty_selection --nocapture`와 `forced_editor_exit_restores_both_native_formats --ignored --nocapture`를 전달한다. `TEMP`와 `TMP`는 worktree의 `build/g091/profiles`로 격리한다.

Rectangle Win32 1건은 두 형식의 작성 자식 강제 종료와 재시작을 통과했다. HWP는 UTF-16 범위 (3, 0), HWPX는 (0, 3)을 복원했다. 두 형식에서 미저장 본문·업무 메타데이터와 원본 바이트가 보존됐다. 시작 복원 뒤 Undo는 빈 이력을 보고했고 도형 선택은 유지됐다. 틀린 앵커, 일반 Rectangle, 회전 글상자는 문서 복원을 막지 않으면서 선택 복원에서 제외됐다. 일반 Win32 강제 종료 1건도 두 형식과 별도 업무를 통과했고 저장소 8건은 스키마 1·2 재시도 및 스키마 3 전환을 포함해 통과했다.

첫 Rectangle 실행은 개체 앵커 문단에 직접 입력을 보냈으나 본문 변경 단언을 충족하지 못했다. 사용자 경로와 같은 Preview 찾기·바꾸기로 별도 일반 본문 문단을 변경한 뒤 재실행했다. 로그는 `build/g091/rectangle.log`, `build/g091/general.log`, `build/g091/store.log`에 있다. 중첩·그룹·복수 글상자와 독립 한글은 이번 실행에 포함하지 않았다.
