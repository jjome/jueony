# G034 네이티브 시작 보기 JSON 백업

기준은 `6b528800a9d73be8c3b48e011005984f4530a4f2`다. 준비 엔진 `51a97fdb577378f1`과 패치 254개의 해시를 대조했다.

백업 v1은 형식 식별자, 버전, 시작 보기 모드와 백분율 모드의 배율만 저장한다. 저장소 회귀는 내보낸 JSON의 정확한 필드, 513바이트 초과, 미래 버전, 중복 버전·배율, 다른 백업 종류, 내부 설정 파일, 합성 credential 필드의 거절을 검사한다. 다른 작성자의 저장 후 오래된 리비전은 충돌이며 실제 쓰기 잠금 아래에서는 Busy다. 각 실패에서 설정 원본 바이트를 대조한다. 성공 후 백업 원본과 별도 합성 업무 및 문서별 설정이 유지된다.

기존 격리 Win32 검사는 실제 파일 대화상자를 합성 입력으로 구동한다. 내보내기와 가져오기 취소, 기존 출력 보호, 손상·미래 버전 입력, 열린 HWP·HWPX 보기와 원본 보존, 새 프로세스에서 정상값 복원을 검사한다. 운영 업무, 자격 증명, 실제 사용자 프로필은 검사에 사용하지 않는다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$c = @('test','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/g034/target')
cargo @c --lib view_preferences::tests -- --nocapture
cargo @c --features native-isolated-desktop-tests --bin jueony-editor-native startup_view -- --nocapture
```

로그는 `build/g034/engine.log`, `build/g034/store.log`, `build/g034/ui.log`에 기록한다. `TEMP`와 `TMP`는 `build/g034/profiles`로 격리한다.

Windows GNU 오프라인 저장소 검사는 9건 통과했다. 별도 프로세스 작성 헬퍼는 상위 검사에서 실행됐다. 격리 Win32 필터는 3건 통과했으며 실제 메뉴 시나리오 2건과 별도 재시작 프로브가 포함된다. 기존 제품 동작이 검사한 범위를 충족해 테스트와 근거만 변경했다. 선택 이후 같은 종류의 유효 JSON으로 입력 파일을 교체하는 경쟁, 원격 파일 시스템과 전원 장애는 재현하지 않았다.
