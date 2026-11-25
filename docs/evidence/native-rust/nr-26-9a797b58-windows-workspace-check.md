# NR-26 9a797b58 Windows 통합 검증

제품 `9a797b58a57be7bacc650d3e10734f91ce468936`, 트리 `5ef508227a3c08c0cb21b2306db53b8f74ab9bcb`. `git archive`의 커밋 ID를 확인해 분리 스냅샷을 만들었다. 아카이브 SHA-256 `f6ded982fce19f05483dd2d8ef0833748fc729f6ad493dd3097116058e04f7e9`. 로컬 준비 엔진 `2d33cc40da36477e`의 256개 패치 이름·지문과 빌드 스크립트에서 계산한 준비 ID를 대조했다. 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

고정 Windows GNU Rust/Cargo 1.93.1과 기존 오프라인 레지스트리 캐시를 사용했다. 소스, Cargo 출력 및 테스트 임시 프로필은 작업트리의 `build/task17/9a797b58` 아래에 분리했다. 명령은 `run.ps1`에 있으며 동시에 두 Cargo 작업을 실행하지 않았다.

~~~powershell
cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu `
  --manifest-path <snapshot>/apps/editor-native/Cargo.toml --target-dir <scratch>/target --all-targets
~~~

**타입 검사 통과, 종료 0.** 기본 기능 설정의 `--all-targets`를 사용했다. 기존 미사용 항목과 일부 Windows 하니스 반환값 등 컴파일러 경고가 있었다. 원시 로그 `check.log` SHA-256 `64ae16c0ee02f22ebca13207398c6a096ecd2461520a28403cda1eac554b0102`. 이 명령은 실행 파일을 배포하거나 테스트를 실행하지 않는다.

한글 2024 대조, 물리 입력·IME·화면 읽기·프린터, 실계정과 정규 설치에서의 전체 업무 흐름은 이번 검사 범위 밖이다. 제품 소스와 공용 main·진행표는 변경하지 않았다.
