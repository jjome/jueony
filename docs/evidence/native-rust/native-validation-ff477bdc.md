# 누적 Windows 검증 · ff477bdc

제품 `ff477bdc65f9fa9b0dd056b67cb1cdee18892417`, 트리 `1b0c400f89a6c152f6d27261e19eb0a86adbb586`, 로컬 ref `codex/jueony-validation-ff477bdc`. 제품 변경 없이 고정 커밋을 Git tar로 내보내 독립 소스 사본에서 검증했다. 관리 worktree는 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`다.

이전 `d7d7deb9`의 E0081은 `ReadSelection`과 `UserStyleShortcuts`가 ID 1637을 공유한 컴파일 오류로 인계받았다. 최초 배정 `d58dec68`의 별도 빌드는 기준 교체가 도착했을 때 의존성 컴파일 단계에서 중단했다. 그 실행의 제품 빌드 결과는 없다. 이전 출력은 `build/rhwp-wrap/validation-d58`에 보존했다. 새 후보는 스타일에 1637을 유지하고 선택 읽기를 1700으로 옮긴다.

| 입력 | SHA-256 |
| --- | --- |
| 제품 Git tar | `7d25bd11bcced79d6ab045a7fd4ab6b1803e86d5d2b55815c4adf1da75335dbb` |
| 준비 엔진 매니페스트 | `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23` |

준비 엔진은 `14adbbf83c779371`이며 원본 커밋은 `1a76570e833917d15817415a53c09ad61ab3203f`다. 기존 준비 소스를 새 스냅샷으로 복사했다. 매니페스트에 기록된 패치 255개의 이름과 SHA-256을 제품 스냅샷의 패치에 대조했고 복사 후 매니페스트도 일치했다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW 및 오프라인 의존성 캐시를 사용한다. 관리 worktree의 `build/rhwp-wrap/validation-ff`에 스냅샷 `source`, 명령·원시 로그를 둔다. 빌드 출력은 이전 실행의 `build/rhwp-wrap/validation-d58/target`을 재사용한다. 아래 명령에 `--target x86_64-pc-windows-gnu --target-dir <validation-d58>/target`을 지정한다.

```powershell
cargo build --locked --offline --jobs 2 --release --manifest-path apps/editor-native/Cargo.toml
cargo test --locked --offline --jobs 2 --release --all-targets --no-fail-fast --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
cargo test --locked --offline --jobs 2 --release --no-run --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
```

격리 Win32는 Cargo가 보고한 하나의 바이너리를 표적별 새 합성 프로필과 비활성 데스크톱에서 순차 실행한다. 제공자 표적은 합성 로컬 응답을 사용한다.

가용 메모리 294MiB에 대한 감독 조정 뒤에는 이미 진행 중인 일반 릴리스와 패키징만 유지했다. 격리 기능 빌드, 전체 Cargo 및 설치 GUI의 대기 작업을 중단했다.

## 일반 릴리스와 패키지

오프라인 일반 릴리스는 종료 코드 0, 46분 42초였다. 공식 `Package-NativeEditor.ps1`로 문서·업무 CLI 포함 패키지도 종료 코드 0으로 만들었다. 경로는 관리 worktree의 `build/rhwp-wrap/validation-ff/package`다. 산출물 해시는 `release.sha256`으로 기록했다.

- 일반 및 패키지 편집기 EXE SHA-256 `a462dd0ff13eb254fe94cd9f779de105d940a8dc0ef4ad96203ac8273a0eb0f7`.
- 패키지 `package.json` SHA-256 `6b0ecb26cbc8c8dc3285c3875d3cc186b0e294f2d9c7f2207723e62ac7315897`.
- `UserStyleShortcuts=1637`, `ReadSelection=1700`이 각각 유일한 소스 매핑이며 두 메뉴 레이블이 패키지 PE에 있음을 확인했다. 실제 HWND 동작과 설치본 메뉴에 대한 런타임 검사는 보류 상태다.

제품 소스, 엔진, 입력 및 실행 해시는 `source.log`, `inputs.sha256`, `release.sha256`에 있다. 기본 Cargo 회귀와 G042/G098, A048/A049, A051/N005, G063, N013, N031, N034, G091의 격리 실행은 메모리 순번 조정으로 미실행이다. 설치 담당은 동일 패키지 경로와 지문을 재사용할 수 있다.
