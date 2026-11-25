# NR-17 N044 공유 잠금으로 저장 실패 후 강제 종료 복구

기준은 `d27acdc7bb54bde8ea407abbee0923262aa85ba6`이다. G091 Win32 강제 종료 하니스의 별도 합성 실행을 사용한다. 부모 프로세스는 합성 원본을 읽을 수 있게 두되 교체를 금지하는 Windows 공유 핸들을 자식 강제 종료까지 유지한다. 자식은 HWP·HWPX 원본을 열어 본문을 편집하고 실제 `WM_TIMER` 디스패치 전에 일반 저장을 호출한다. 저장 오류 후 미저장 개정과 본문을 확인한다. 실제 타이머가 스키마 3 복구 레코드를 게시한 뒤 해당 자식만 종료한다.

다른 업무에서 복구가 보이지 않는지 확인한 뒤, 원래 업무의 새 프로세스에서 복구 창을 승인하고 같은 형식으로 사본을 저장한다. 별도 프로세스에서 사본을 다시 열어 복구 본문을 검사한다. 부모는 실패·종료·복구의 각 경계에서 합성 원본의 바이트를 대조한다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:TEMP = (Resolve-Path build/n043-lock/profiles).Path
$env:TMP = $env:TEMP
$env:JUEONY_N044_RECOVER_AFTER_SHARING_DENIAL = '1'
cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --target-dir build/n043-lock/target --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native forced_editor_exit_restores_both_native_formats -- --ignored --nocapture
```

환경 변수 없이 실행하면 기존 외부 변경 시나리오를 사용한다. 제품의 복구 게시·선택 경로는 변경하지 않았다.

Windows GNU 오프라인 격리 표적이 두 형식에서 통과했다. 공유 잠금 시나리오는 build/n043-lock/n044-locked-crash.log, 추가 링크 없이 같은 바이너리로 실행한 기존 외부 변경 시나리오는 build/n043-lock/n044-existing-external-change.log에 기록했다. 링크는 기존 2GiB 확인 실행기를 사용했다.
