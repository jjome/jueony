# R02 네이티브 편집기 직접 엔진 의존 검사

기준 `9ca0482459f57546393233231c571344d1ae3bc2`. 기존 `Test-NativePreparedEngine.ps1`은 준비 엔진의 패치·소스 지문을 비교한다. reference observer 검사는 Win32 디렉터리 변경 관찰을 다룬다. 문서 계약 검사는 서비스 동작을 확인한다. R13 근거에는 Cargo 매니페스트를 수동으로 확인한 결과가 있었으나 편집기의 직접 `rhwp` 의존을 거절하는 조건은 없었다.

준비 엔진 검사에 `cargo metadata --offline --locked --no-deps` 한 단계를 추가했다. 앱의 일반·대상별·빌드·개발 의존에서 원래 패키지 이름 `rhwp`를 거절하고, 일반 로컬 `rhwp-wrap` 의존을 확인한다. 별도 경로의 Cargo는 `-Cargo`로 지정할 수 있고, 기본 탐색은 프로세스의 `CARGO`, 저장소 로컬 Cargo, PATH 순이다. 준비 엔진의 비교 및 성공 결과 구조는 유지했다.

경계 소유자는 NR-01의 래퍼와 NR-02의 앱 어댑터다. `engine/rhwp-wrap`의 고정 `rhwp` 연결과 앱의 래퍼 값 타입 재노출은 의도된 공개 계약이다. 이번 검사는 Cargo 직접 의존만 자동 판정한다. 공개 Rust 시그니처에서 우회 재노출된 업스트림 타입의 추적과 의도하지 않은 전이 의존은 미검증이다.

Windows Cargo 1.93.1에서 정상 래퍼 전용, 고정 엔진 직접 의존, 이름을 바꾼 Windows 빌드 및 개발 의존, 래퍼 누락, 준비 소스 변조 등 합성 6건이 통과했다. 기존 변조 회귀 8건도 통과했다. 실제 앱 매니페스트와 독립 정식 준비본의 검사 결과는 엔진 `2d33cc40da36477e`, 256패치, 소스 2,117개였다. Rust 링크와 외부 네트워크는 사용하지 않았다.

전용 작업트리의 `build/r02-engine-dependency/` 아래에 원시 `synthetic.log`, `official.log`, `existing-checker.log`, `source-audit.log`와 합성 실행 스크립트 `test.ps1`이 있다. 정상 제품 검사에는 아래 명령과 준비된 두 독립 소스 경로를 사용한다.

```powershell
./scripts/Test-NativePreparedEngine.ps1 -Cargo $cargo -PreparedEngine $prepared -ReferenceEngine $reference
```

영구 회귀는 기존 준비본 변조 검사와 함께 실행한다. 유효한 래퍼 전용 Cargo 매니페스트를 통과시키고, 같은 매니페스트에 Windows 대상 개발 의존으로 별칭 `engine`을 추가하면 원래 패키지 `rhwp`를 식별해 거절한다. Windows Cargo 1.93.1에서 기존 8건과 새 2건이 모두 통과했다. 로그는 `build/r02-engine-dependency/permanent-regression.log`에 있다.

```powershell
./scripts/test-native-prepared-engine.ps1 -Cargo $cargo `
    -PreparedManifest (Join-Path $prepared '.jueony-prepared.json') `
    -OutputDirectory $newScratchDirectory
```
