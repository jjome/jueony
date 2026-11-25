# NR-17 N043 별도 프로세스의 Windows 공유 잠금

기준은 `87c71f8a34c4b402af26a86a91329b535f77951f`이다. 준비 엔진 `14adbbf83c779371`의 패치 255개 해시를 확인했다. 기존 Shell 선택 경합 회귀의 HWP·HWPX 합성 문서와 폐기용 프로필을 사용한다.

정상 Save As로 열린 사본을 활성 탭의 연결 원본으로 사용한다. 후속 편집 뒤 별도 PowerShell 프로세스가 `FileShare.None`으로 이 파일을 열고 준비 신호를 보낸다. 잠금 중 파일 세션의 일반 저장을 호출하고 파이프를 닫아 잠금을 해제한다. 재시도 전에 연결 원본의 파일 ID와 SHA-256, 활성 경로와 미저장 개정, 최초 원본의 ID와 SHA-256, 별도 기존 대상 바이트를 비교한다. 메뉴의 일반 저장으로 재시도한 뒤 사본을 재열어 후속 편집을 확인한다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:TEMP = (Resolve-Path build/n043-lock/profiles).Path
$env:TMP = $env:TEMP
cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --target-dir build/n043-lock/target --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_current_file_session_preserves_failed_saves_and_rebinds_both_formats -- --nocapture
```

자식은 해당 테스트가 만든 문서만 열고, 표준 입력이 닫히면 잠금을 해제한다. 실패 시 오류 확인 창 대신 앱 파일 세션의 오류 값을 확인한다. 정상 재시도는 메뉴를 사용한다.

Windows GNU 오프라인 표적 1건 통과. 두 형식의 잠금 중 저장은 WriteFailed를 반환했고, 잠금 해제 후 일반 저장과 재열기가 성공했다. 로그는 build/n043-lock/windows-gated.log다. 첫 빌드는 가용 메모리가 2GiB 미만이었을 때 앱 링크 전에 중단했다. 재개 시 작업트리의 제외 경로에 둔 검수용 링커 실행기가 각 링크 전에 가용 메모리 2GiB를 확인했다.
