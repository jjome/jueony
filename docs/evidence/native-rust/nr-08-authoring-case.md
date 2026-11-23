# NR-08 새 문서 작성 비교 입력

2026-11-23 · Windows x64 GNU · 개발 빌드

Jueony 공개 API에서 빈 A4 문서에 한글 제목과 본문 44문단을 넣고, 2×2 표와 한글 셀을 작성했다. 엔진은 두 쪽으로 배치했다. 실제 HWP·HWPX를 각각 저장하고 다시 열어 제목, 쪽 수와 표 셀 `확인 완료`가 유지됨을 검증한 다음 같은 버전을 PDF로 내보냈다. [작성 사례 코드](../../../apps/editor-native/examples/authoring_case.rs)

Windows Cargo 환경을 준비한 뒤 빈 출력 폴더를 지정한다.

```powershell
pwsh -NoProfile -File scripts/Build-RhwpWrap.ps1 -Component Editor -Action Prepare
$caseFolder = Join-Path $PWD ('build/authoring-case-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $caseFolder | Out-Null
cargo run --locked --manifest-path apps/editor-native/Cargo.toml --example authoring_case -- $caseFolder
```

| 생성 파일 | SHA-256 |
| --- | --- |
| `authoring-case.hwp` | `5476891c370d5b7a19d6f7139785d6492813eab918d27f30f85db52008187dc8` |
| `authoring-case.hwpx` | `747d1e1a343b9bf3c2d67cbdcae8601d7fab0ded62857e99802ec0afc5e5cd65` |
| `authoring-case.pdf` | `1b169a86a714a61ee83ce3555e5df78b47da813ae451e5f3548e179914fd48b9` |

독립 PDF 추출과 PNG 확인에서 1쪽은 본문 40번째 줄까지, 2쪽은 41~44번째 줄과 표를 표시했다. PDF 두 쪽의 크기는 `595.28 × 841.86 pt`였고 HWPX의 `Contents/section0.xml`에서도 본문과 셀 내용을 확인했다. 두 실행의 파일 바이트는 동일했다. 준비한 출력 폴더는 로컬 `build/native-main-migration/authoring-probe/output-131547`이고 `reopen.log`의 SHA-256은 `0f7b2559e4b6a4798d617a6302a981c085ca8eb01caddee09171e94f8e9191a1`이다.

PDF 변환기가 대체 고정폭 글꼴 `D2Coding`의 부재를 기록했다. 이 사례의 본문과 표는 추출과 표시에서 읽을 수 있었다. 한글 2024의 등록 실행 파일과 COM 클래스를 현재 환경에서 확인하지 못해 독립 열기·재편집·인쇄 비교는 대기 중이다. [첫 작성 사례 완료 기준](../../149-native-rust-work-plan.md#첫-작성-사례의-완료-기준)
