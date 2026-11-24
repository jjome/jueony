# A035 단순 본문 표 행 삽입 공개 API

기준 `9ca6fbeddf83e2c3482edf6821997574a023d311`, 전용 ref `codex/a035-row-9ca6fbed`.

`rhwp-wrap`과 앱의 `insert_simple_table_row`가 기존 수동 편집 트랜잭션을 재사용한다. 인덱스는 0부터 시작하며 현재 행 수와 같으면 끝에 붙인다. 셀 그리드, 직접 본문 소유 주소, 문서 리비전을 검사한다. 기존 평면 표 검사로 병합, 중첩 제어, 보호, 반복 머리행과 기타 복합 구조를 거절한다. 편집 뒤 한 쪽 그리드를 다시 검사하고 대상 페이지나 전체 페이지 수가 바뀌면 복구한다. 기존 수동 메뉴와 AI 전송은 별도 경로다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 공식 준비 엔진 `14adbbf83c779371`과 기존 오프라인 캐시를 사용한다.

```powershell
$out = 'build/rhwp-wrap/a035-row'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --test native_table_flow -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/flow-final.log"
exit $LASTEXITCODE
```

## 실제 결과

고정 준비 엔진의 패치 SHA-256 255개가 일치했다. `native_table_flow` 5건이 통과했다. A035는 HWP와 HWPX에서 가운데 행 삽입과 끝 행 추가 후 같은 형식 사본을 별도 편집기로 재열었다. 3×2 그리드 주소, 빈 새 행, 기존 Unicode 셀, 표 폭과 한 쪽 레이아웃을 확인했다. 한 번의 Undo로 이전 레이아웃이 복원됐으며 원본 파일 바이트가 일치했다.

잘못된 소유 주소와 인덱스, 오래된 리비전, 병합·보호·중첩 표를 거절했다. 양형식의 키 큰 표에서 삽입 후 페이지 클립 초과가 실제로 발생했고, 레이아웃과 직렬화 바이트가 복원됐으며 Undo 이력도 생기지 않았다. 기존 수동 행 삽입과 표 분할·결합 회귀도 통과했다. 새 vendor 패치는 필요하지 않았다. AI 승인, 메뉴 및 외부 한글 앱은 미실행이다.
