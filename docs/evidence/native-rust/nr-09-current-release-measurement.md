# NR-09 통합 Windows 릴리스 계측

계측 소스는 `3b84a3ee52ba704446d9595acf2ae7533fb07f76`이다. `6fa718ca3`와 준비 엔진 패치 목록은 동일하다. 공식 엔진 `d92435920afca0e9`의 268개 패치 이름과 SHA-256을 소스와 대조했고, 전용 작업트리의 Cargo용 준비본에 복사한 매니페스트 SHA-256은 `9a4db85f332e97059d373cfdabe47e71c815ffc38459c3b05e115dc824f0addd`였다.

## 빌드와 입력

공용 `scripts/Invoke-NativeVerificationBatch.ps1`에 커밋 전체 SHA와 `-CacheKey nr09-editor-baseline -IsolatedCache`를 전달한다. 프로젝트 로컬 Windows GNU Rust 1.93.1, LLVM MinGW UCRT, 기존 Cargo registry를 사용한다. 실행 블록의 명령은 아래와 같다.

```powershell
& $cargo build --offline --locked --release --jobs 1 --target x86_64-pc-windows-gnu `
    --manifest-path apps/editor-native/Cargo.toml --example editor_baseline
```

Runner가 격리 캐시를 정리하기 전에 릴리스 예제와 SHA-256을 출력 폴더로 복사한다. 원래 [NR-08 2쪽 합성 시료](nr-08-authoring-case.md)를 그대로 읽는다. HWP SHA-256은 `5476891c370d5b7a19d6f7139785d6492813eab918d27f30f85db52008187dc8`, HWPX는 `747d1e1a343b9bf3c2d67cbdcae8601d7fab0ded62857e99802ec0afc5e5cd65`다. 시료는 원본 저장소의 `build/native-main-migration/authoring-probe/output-131547`에 있다.

## 계측 방법

기존 73쪽 실행기의 Windows CPU·가용 메모리 표본으로, 컴파일·링크 프로세스 0개, 시스템 CPU 35% 이하, 가용 메모리 2GiB 이상을 요구한다. 각 형식의 예제 프로세스는 3회의 준비 실행을 제외하고 30회를 기록한다. HWP→HWPX, HWPX→HWP, HWP→HWPX 순으로 독립 프로세스 세 쌍을 실행하고, 각 입력을 실행 전후 재해시한다. 각 쌍의 CSV는 [기존 판정기](nr-09-regression-budget.ps1)에 따로 적용한다.

73쪽 최신 배포본은 이번 예제 빌드와 별개의 입력이다. 기존 52차 실행기는 고정된 이전 제품 지문과 폐기 Known Folder 조건을 사용한다. 이번 통합 소스의 키트·매니페스트를 그 실행기에 등록하기 전에는 과거 73쪽 계측을 최신 제품 결과로 해석하지 않는다.

## 현재 릴리스 결과

릴리스 빌드 종료 0, 공용 runner의 격리 캐시 정리 완료. 두 형식 모두 세 번 실행해 여섯 프로세스가 종료 0이었다. 입력 파일 지문은 각 실행 전후 같았다. 호스트 표본 25건에서 빌더 0개, CPU 11.69–25.22%, 가용 메모리 4,751,560,704–5,596,815,360 B를 기록했다.

표는 별도 실행의 p50과 p95에서 관측한 최솟값–최댓값(ms)이다.

| 경로 | HWP p50 | HWP p95 | HWPX p50 | HWPX p95 |
| --- | ---: | ---: | ---: | ---: |
| 새 문서와 첫 쪽 배치 | 5.191–5.309 | 5.362–5.954 | 5.179–5.217 | 5.360–5.400 |
| 열기와 첫 쪽 배치 | 11.193–11.683 | 11.538–12.754 | 10.772–10.968 | 11.237–11.730 |
| 한 글자 편집과 첫 쪽 배치 | 8.806–9.124 | 9.092–10.400 | 8.020–8.083 | 8.319–8.491 |
| 둘째 쪽 요청 | 3.906–3.952 | 4.067–4.435 | 3.786–3.813 | 3.913–4.005 |

2쪽 예산은 세 쌍 각각 16/16, 총 48/48 통과했다. 통합 판정기는 이번 빌드의 73쪽 입력 누락을 각각 `incomplete`로 보고한다. 과거 기준과 이번 실행은 호스트 부하가 통제된 동시 대조가 아니므로 개선율을 산정하지 않았다. 73쪽 배포 창, 한글 2024, 레거시 제품은 이번 실측에 포함되지 않는다.

지정 작업트리의 `build/nr09-exact-release-3b84a3ee`에 빌드 출력, `measure-cef667a68934486ab5a198c9d2e05949` 하위에 6개 CSV, 호스트 표본과 예산 결과를 보관했다. 해당 작업트리에서 실행한 단계는 `pwsh -NoProfile -File build/nr09-build-3b84a3ee.ps1`, 이어서 `pwsh -NoProfile -File build/nr09-measure-3b84a3ee.ps1`이다.

| 산출물 | SHA-256 |
| --- | --- |
| `editor_baseline.exe` | `7a653d25f66793709a9a92490f7f00dfe9311cd446bd7f6a1cfdd85c464d1ebb` |
| `cargo.log` | `9560565536df66ee7ccd982a14f6ffe8afd29770aaba4792067d5b0d2bc61c4b` |
| `batch-receipt.json` | `be44249d4f3d6054b6231a5b097d1a46446edfc6dce07198729c45c78ab78c73` |
| `host.jsonl` | `76174ceac6f34679370dc68d207508b340131b12de0062cf93746a2f95008e09` |
| `sha256.txt` | `5150503ed2d251580f2b038e3e1ba6de42da64fd68e5608ebcf50bf2bbdb448a` |
