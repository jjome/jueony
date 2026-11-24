# A036 단순 표 열 삽입 공개 API 검수

기준 `acc51bb75cf8642527be88f2d8263fc783ff2320`, 전용 ref `codex/a036-column-acc51bb7`.

기존 `rhwp-wrap` 및 앱 공개 포트 `insert_table_column`을 재사용한다. 한 쪽의 평면 비병합 본문 표에서 선택 열의 왼쪽 또는 오른쪽에 빈 열을 넣는다. 새 열은 선택 열의 너비를 사용하며 기존 열의 너비와 셀 내용·서식을 보존한다. 적용 전후의 대상 페이지, 표·셀 배치와 표 밖 렌더링을 대조한다. 캡션이 붙은 표는 지원 범위 밖이다.

## 재현

Windows GNU Rust 1.93.1, LLVM MinGW, 준비 엔진 `14adbbf83c779371` 및 기존 오프라인 캐시를 사용한다. 신규 링크 전 가용 물리 메모리가 2 GiB 이상인지 확인한다.

```powershell
$out = 'build/rhwp-wrap/a036-column'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --test native_table_columns -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/columns-final.log"
exit $LASTEXITCODE
```

## 결과

패치 SHA-256 255개가 일치했다. `native_table_columns` 3건이 통과했다. 양형식의 좌·우 삽입 결과를 같은 형식의 디스크 사본에서 재열어 한 쪽 표 주소, 2×3 그리드, 빈 새 열, 열 너비와 기존 셀의 Unicode 및 글자 서식을 확인했다. 한 Undo로 원래 레이아웃과 인코딩 바이트를 복원했고 입력 파일은 보존됐다.

캡션 표의 좌·우 삽입은 HWP와 HWPX에서 거절됐고 각 원본 캡션, 레이아웃, 바이트 및 Undo 이력이 보존됐다. 오래된 리비전, 잘못된 주소·열 인덱스, 폭 초과를 거절하는 기존 검사도 통과했다. 실제 Win32 메뉴, Agent 연결 및 외부 한글 앱은 이번 검수에서 실행하지 않았다.
