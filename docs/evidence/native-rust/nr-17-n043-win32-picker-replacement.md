# NR-17 N043 Win32 저장 선택 직후 같은 이름 교체

기준은 `9ca6fbeddf83e2c3482edf6821997574a023d311`이다. 기존 Windows GNU 오프라인 대상과 준비 엔진 `14adbbf83c779371`의 캐시를 재사용했다. 격리 Win32 데스크톱에서 HWP·HWPX 합성 문서 및 임시 프로필로 실행한다.

실제 `IFileSaveDialog`가 비어 있는 선택 경로를 반환한 직후, 테스트가 준비한 합성 문서를 그 이름으로 이동한다. 정상 응용 프로그램과 같은 파일 세션에 경로를 전달해 `TargetExists`를 확인한다. 실패 시 편집 문서의 dirty 개정과 연결 위치, 원본 및 외부 문서의 파일 ID와 SHA-256을 확인한다. 두 파일을 재열어 내용도 비교하고 별도 기존 대상의 바이트를 확인한다. 이후 기존 테스트의 메뉴 취소와 정상 저장 재시도 및 재열기로 이어진다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:TEMP = (Resolve-Path build/n001/n043-profiles).Path
$env:TMP = $env:TEMP
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --target-dir build/n001/target --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_current_file_session_preserves_failed_saves_and_rebinds_both_formats -- --nocapture
```

첫 실행은 메뉴의 별도 파일 오류 확인을 닫는 절차가 없어 중단했다. 기존 파일을 직접 선택한 두 번째 실행에서는 저장 경로 검증이 `AlreadyExists`를 반환했다. 처음에는 선택 결과의 경로 검증 전에 파일을 이동해 `AlreadyExists`를 받았다. 최종 검사는 Shell과 경로 검증이 반환된 직후 파일을 이동하고 저장 세션을 호출한다. 오류 확인 창의 표시 자체와 별도 공유 잠금은 이번 검증 범위 밖이다. 제품 로직, 복구 writer와 메뉴 등록은 수정하지 않았다.

최종 Windows GNU 표적 1건이 통과했다. HWP와 HWPX 모두 경합 실패, 파일 보존, 정상 재시도 및 재열기를 확인했다. 로그는 build/n001/n043-picker-verified.log에 있다.
