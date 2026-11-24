# NR-25/26 d7d7deb9 Windows 정규 설치 차단

작업 17 · 2026-11-25 · 제품 `d7d7deb924feb9f8cce30c34ee01d4c56969a975`

고정 Git 아카이브 ID와 SHA-256 `bdb1ca41067533ae65e8ee6389c55750c600539d84e5136b5bd2d2140eee932a`를 확인했다. 원래 작업 폴더의 준비 엔진을 독립 경로에 복사했다. 엔진 `14adbbf83c779371`, 기준 `1a76570e833917d15817415a53c09ad61ab3203f`, 패치 255개의 파일명·SHA-256과 두 준비 스크립트의 입력 지문을 대조했다. 준비 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`이다.

## 직접 확인한 컴파일 차단

고정 소스 `apps/editor-native/src/document_menu.rs` 105행의 N013 `UserStyleShortcuts = 1637`과 186행의 N031 `ReadSelection = 1637`이 같은 비조건부 `#[repr(u16)]` 열거형에 있다. 메뉴 ID 검증 목록에도 두 항목이 같은 값으로 등록돼 있다. 원본 열거형 전체를 그대로 추출하고 행 번호를 유지해 Rust 1.93.1 Windows GNU 메타데이터 컴파일을 실행했다. 결과는 **`E0081`, 종료 코드 1**이다.

```powershell
$run = 'build/task17/d7d7deb9'
$file = "$run/source/apps/editor-native/src/document_menu.rs"
$lines = Get-Content -LiteralPath $file
$start = (Select-String -LiteralPath $file -Pattern '^#\[repr\(u16\)\]$' |
  Select-Object -First 1).LineNumber - 1
$end = $start
while ($lines[$end] -cne '}') { $end++ }
$derived = "$run/document_menu_enum.rs"
(@('') * $start) + @($lines[$start..$end]) | Set-Content -LiteralPath $derived
& $fixedRustc --edition=2024 --target x86_64-pc-windows-gnu `
  --crate-name document_menu_enum --crate-type lib --emit metadata --out-dir $run $derived
```

정규 릴리스 실행 준비는 직접 차단을 확인한 뒤 이전 대상 캐시 복사 단계에서 중단했다. 따라서 전체 Cargo 릴리스 명령의 종료 결과, 이 기준의 배포 패키지 및 실행 파일은 없다.

| `build/task17/d7d7deb9/` 증거 | SHA-256 |
| --- | --- |
| `engine-preflight.json` | `3bbdbce6b2ed866fa374742b0cd5b3f0eadfc1ecabb242ce8b56c2b719a76b17` |
| 아카이브의 `document_menu.rs` | `8c0bf7537e3a2a717c24d617e6659135f18dda4cf81bf2757c82a36f685ba15a` |
| `document_menu_enum.rs` | `2fce317dd6506b85d5f6794285da24850d10a7ed360f972bdeb2d3480881ab0c` |
| `menu-preflight.log` | `49097b2211db3942cb83eb539bfcB3cc3fb819f3f9c913823614c40fafcdf441` |

## 설치 재착수 조건

통합 담당에서 N013·N031에 서로 다른 ID를 배정하고 검증 목록까지 맞춘 새 제품 SHA가 필요하다. 이후 같은 255패치 준비 엔진을 대조해 오프라인 릴리스 및 N045 CLI·GUI를 실행한다. 소스에는 A049 **다음 표 붙이기** `1782`, 앱 전용 본문 PNG 복사·붙여넣기 `1625/1626`, N013·N031의 편집 메뉴 라벨이 보인다. N034 **원본 확인**은 주 창 메뉴가 아니라 참고 자료 선택 창의 버튼 `117`이다. 모두 고정 소스에서 확인한 위치이며 정규 설치 동작·등록, 두 형식 Save As·재열기, N045 및 N038은 `NOT_RUN`이다.
