# N013 Windows 사용자 스타일 번호 재시작 복원

고정 기준은 `f2734e6de57a2dc97aa5427df538c9be3c9c6331`이다. 검수용 기준에는 공식 보정 `ff477bdc65f9fa9b0dd056b67cb1cdee18892417`의 메뉴 변경만 적용해 254개 패치 엔진을 유지했다. 기존 Win32 사용자 스타일 번호 배정 창과 사용자 프로필의 보기 설정 저장소를 사용한다.

- 저장된 HWP·HWPX를 변경 없이 연 상태에서 배정을 명시 확인하면, 업무 ID와 정규 문서 경로로 구분한 프로필에 원본 파일의 SHA-256과 슬롯을 함께 저장한다. 복원은 현재 파일 바이트와, 해당 문서에서 유일한 사용자 문단 스타일 이름·ID를 다시 확인한다. 파일 바이트가 달라진 경우 이전에 배정한 번호 입력은 편집을 중단하며, 새 배정을 확인할 수 있다. 다른 업무나 미배정 번호는 G020 기본 매핑을 사용한다.
- 프로필의 기존 보기 설정을 읽는 형식은 그대로다. 전용 스키마 1 파일이 없는 기존 프로필은 빈 배정으로 시작한다. 확인 창을 띄우기 전에 관측한 스냅샷을 잠금 안에서 비교하고, 같은 디렉터리에서 임시 파일을 동기화한 뒤 교체한다. 경쟁·공유 오류·잘못된 스키마에서는 저장과 새 세션 배정을 중단한다.
- 문서에 파일 경로가 없거나 저장하지 않은 변경이 있으면 창 세션 배정만 가능하다. 다른 경로에 저장하거나 원본 바이트가 달라지면 다음 실행에서 다시 승인해야 한다. 저장된 문서 전체를 비교하므로 스타일과 무관한 바이트 변경도 재승인 대상이다.

## 재현

Windows GNU Rust 1.93.1과 LLVM MinGW, 고정 오프라인 Cargo 캐시를 사용한다. `scripts/Test-NativePreparedEngine.ps1`로 준비 엔진 소스 ID `51a97fdb577378f1`, 패치명·SHA-256 254개, 참조 소스 파일 2,117개의 일치를 확인했다. `CARGO_TARGET_DIR`은 `build/n013-persistence/target`, `TEMP`·`TMP`·`APPDATA`·`LOCALAPPDATA`는 테스트 전용 `build/n013-persistence/profile`로 지정한다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --lib --features native-isolated-desktop-tests n013 -- --nocapture
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --bin jueony-editor-native --features native-isolated-desktop-tests --no-run
# 아래 세 실행에는 위 빌드가 출력한 테스트 실행 파일을 사용한다.
& $n013TestBinary n013_native --nocapture
& $n013TestBinary g020_default_style_shortcut --nocapture
& $n013TestBinary win32_menu_ids_match_only_genuine_menu_commands --nocapture
```

Win32 재시작 검사는 실제 편집기 창 코드가 링크된 별도 테스트 프로세스를 같은 폐기용 프로필로 띄운다. 부모 프로세스에서 실제 Win32 번호 배정 메뉴와 확인 창을 구동하고, 새 프로세스에서 Ctrl+2 메시지를 편집기 입력 경로에 전달한다. 적용 결과와 Undo 뒤 사본을 저장해 다시 읽는다. 서로 다른 업무와, 이름·ID가 같고 다음 스타일 정의만 바꾼 같은 경로의 문서를 각각 대조한다.

기준의 첫 Windows 빌드는 번호 배정과 선택 범위 읽기가 메뉴 ID `1637`을 공유해 E0081로 중단됐다. 공식 보정은 번호 배정을 `1637`에 두고 선택 범위 읽기를 `1700`으로 옮긴다. 최초 오류는 `build/n013-persistence/test.log`에 남겼다.

라이브러리 N013 표적 검사 3건은 통과했다. 기존 양형식 편집과 세션 범위, 기존 보기 설정 호환, 동시 저장 충돌, 잠금 해제 뒤 재시도, 잘못된 스키마를 확인했다. 로그는 `build/n013-persistence/model.log`다. 기본 샌드박스에서는 `CreateDesktopW`가 `0x80070005`로 거부됐다. Win32 창 검사는 테스트 전용 프로필을 지정하고 데스크톱 생성이 허용된 세션에서 실행한다.

공식 보정 기준의 오프라인 Win32 빌드와 테스트를 완료했다. N013 Win32 필터는 2건을 통과했고, 실제 메뉴를 구동하는 본 검사 안에서 두 파일 형식의 새 프로세스 확인 6건을 수행했다. 승인 복원과 한 번의 Undo, 다른 업무의 G020 기본 동작과 Undo, 같은 이름·ID의 변경된 정의에서 키 입력 중단을 각각 확인했다. G020 전 번호·양형식 회귀 1건과 메뉴 매핑 검사 1건도 통과했다. 로그는 `build/n013-persistence/official-build.log`, `official-win32.log`, `g020.log`, `official-menu.log`에 있다. 준비 엔진 비교 결과는 같은 폴더의 `engine.log`에 있다.

기관 정책 배포, 이동 가능한 기관 프로필 가져오기, 패키지 배포판 실행, 실제 한글 2024와 외부 계정은 범위 밖이다. 합성 기관 환경은 앱 프로필과 업무 저장소를 생성해 구성한다.
