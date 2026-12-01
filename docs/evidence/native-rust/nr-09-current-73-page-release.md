# NR-09 현재 정규 GUI 73쪽 비교

비교 대상은 로컬 통합 소스 `38091786e35e8c9d754a8f3738f4d4cd8f7c2619`, 기준은 보존된 포터블 `4bde1a73`이다. 후보는 정규 엔진 `d92435920afca0e9` (268패치), 기준은 `ccf528d99a449241` (257패치)로 서로 다른 배포본 전체를 비교한다. 지표는 프로세스 시작부터 같은 PID의 문서 제목 HWND까지다.

## 준비

공용 실행기 `Invoke-NativeVerificationBatch.ps1`의 공유 캐시 `build/nr26/native-integration/target`을 사용했다. 이전 2쪽 릴리스의 최적화 엔진은 격리 캐시 정리로 남아 있지 않았다. 공유 인쇄 시험과 같은 경로를 쓰되, 이 실행은 기본 최적화 릴리스이며 인쇄 시험의 엔진 `opt-level=0`이나 다른 Cargo 프로필 덮어쓰기를 사용하지 않는다. 엔진 원본은 공유 준비본을 읽기 전용으로 사용하고, 매니페스트 SHA-256 `9a4db85f332e97059d373cfdabe47e71c815ffc38459c3b05e115dc824f0addd`와 통합 소스의 패치 이름·지문을 대조한다.

4쪽 인쇄 검수 `2955150105797432b199a34e44a6def2e555274a`의 공용 영수증이 `PASSED`이고 scratch 정리가 끝났음을 확인한 뒤, 전용 작업트리의 `build/nr09-gui-38091786e.ps1`에서 아래 Cargo 명령을 사용했다.

```powershell
cargo build --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu `
    --target-dir $sharedCache --bin jueony-editor-native `
    --manifest-path "$frozenSource/apps/editor-native/Cargo.toml" --message-format=json-render-diagnostics
```

기존 73쪽 합성 파일은 `build/nr17-save-response/verified-60bbf990`에서 읽는다. HWP SHA-256 `b1456ea500e6bfba439f826d952986f7a3359028161b1405fa674f217f960a7a`, HWPX `8789fc18599ce4c5c12cb51f0a98fdf506e51caab51dc7318f29c2f9daf021cf`이다. 기존 보존 ZIP의 기준 제품을 격리 작업트리 안에서 풀어 사용한다.

첫 GUI 빌드는 동결 아카이브에 `storage.rs`의 Windows 보조 모듈이 빠져 종료 101이었다. 같은 커밋에서 `apps/editor/src-tauri/src`를 함께 묶어 새 출력 경로로 재시도했다. 재시도에서 Cargo는 최적화 `rhwp`를 `fresh: true`로 기록했고, GUI 빌드는 5분 18초에 종료 0이었다. 첫 빌드 원시 출력은 `build/nr09-gui-38091786e`, 성공 영수증과 GUI 전용 패키지는 `build/nr09-gui-38091786e-retry`에 남겼다.

| 산출물 | SHA-256 |
| --- | --- |
| 후보 GUI | `5b2382e5f907c75201b40e1892483296dd21345e0e585672559d878b1eb9b939` |
| 후보 `package.json` | `8909ae07fc07c015753c0f60bbc447280dec111648ca5f364b603974fc7a1422` |

두 키트와 양형식 입력은 [봉인 하니스](nr-09-sealed-73-page-kit.md)의 `-FingerprintsOnly`를 통과했다. 호스트 표본은 `build/nr09-host-38091786e.ps1`로 별도 기록했다. 계측 호출은 매 쌍 새 폐기 셸에서 `pwsh -NoProfile -File build/nr09-pair-38091786e.ps1 -Output build/nr09-windows-38091786e`로 실행했다.

## 계측 결과

HWP·HWPX 각각 첫 관측 1쌍, 예열 1쌍, 이전 제품 선행 3쌍, 최신 제품 선행 3쌍이 유효했다. 총 16개 서로 다른 폐기 프로필에서 32개 제목 창 관측·정상 종료·입력 재해시를 확인했다. 호스트 표본 248건에서 컴파일·링크는 0개, CPU 1.31–33.91%, 가용 물리 메모리 5,002,940–5,349,904 KiB였다.

| 형식 | 실행 위치 | 기준 p50 | 후보 p50 | 예산 상한 |
| --- | --- | ---: | ---: | ---: |
| HWP | 첫 번째 | 293.72 ms | 180.40 ms | 367.15 ms |
| HWP | 두 번째 | 285.09 ms | 159.10 ms | 356.37 ms |
| HWPX | 첫 번째 | 305.81 ms | 174.48 ms | 382.26 ms |
| HWPX | 두 번째 | 276.33 ms | 161.94 ms | 345.41 ms |

이번 73쪽의 4개 예산은 모두 통과했다. [앞선 통합 소스의 2쪽 실측](nr-09-current-release-measurement.md) 1차 CSV를 함께 넣은 판정 결과는 20/20과 종료 0이었다. 두 규모의 입력은 각각 명시한 소스로 측정했다. GUI 관측값은 첫 페인트·캐럿·스크롤의 지연을 포함하지 않는다.

| 산출물 | SHA-256 |
| --- | --- |
| GUI 공용 빌드 영수증 | `fc204f3b2963d70105f556c199381ac091f8b495c3d2a0525a46d7656f1313f9` |
| `host.jsonl` | `5ded1136efb9328ce31769771d5f5fbf45a18fc3e5b0021e7a7950a7ec293aa1` |
| `regression-budget.json` | `597dcff328d79e764f764719e94d0cb4cea900c5fb53fcfa08cd366822c90885` |
| `log-sha256.txt` | `8d37a6828e194f44ab29e9288c9eb9ca1d083c99b02b5db9f03b6eed3fce1d00` |
