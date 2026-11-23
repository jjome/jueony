# NR-08·NR-26 새 A4 문서 검수

작업 17 · A001/A002/A031/A032, N041/N042, R15, N025~N027

## 재현

고정 엔진과 Windows GNU Rust 도구를 준비한다. 검수할 리비전에서 아래 예제를 빌드하고 실행한다. 생성기와 PDF 검수 실행기는 각각 새 출력 경로를 받는다. `$pdfInfo`, `$pdfToText`, `$pdfToPpm`에는 로컬 Poppler 실행 파일의 절대 경로를 지정한다. 작업 실행에서는 Poppler 26.07.0과 이전 검수에서 확보한 `pdftotext.exe`를 사용했다. 별도 위치의 실행 파일로 번들 DLL을 사용할 때는 번들의 `bin`을 PowerShell 세션의 `PATH`에 추가한다. [기존 Poppler 도구 준비 기록](nr-07-cli-pdf-poppler.md)

이 작업에서는 원래 로컬 작업 폴더의 준비 소스를 사용했다. 복사 전에 엔진 커밋, 253개 패치 이름과 SHA-256 및 준비 스크립트로 계산한 소스 ID `1bf746d86ab660f6`을 대조했다. 작업 트리에 복사한 매니페스트의 SHA-256은 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`다. [Windows 빌드 스크립트](../../../scripts/Build-RhwpWrap.ps1)

```powershell
New-Item -ItemType Directory -Path build/task17 -Force | Out-Null
cargo run --locked --offline --jobs 2 --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --target-dir build/task17/target `
  --example verify_authoring_pair -- build/task17/a4
& ./scripts/Verify-NativeAuthoringPair.ps1 -CorpusDirectory build/task17/a4 `
  -PdfInfo $pdfInfo -PdfToText $pdfToText -PdfToPpm $pdfToPpm `
  -OutputDirectory build/task17/a4-comparison
```

빈 문서에 제목, 번호를 붙인 44개 한글 문단, 2×2 표, 모든 쪽에 반복되는 머리말을 작성한다. 같은 문서에서 HWP와 HWPX를 각각 저장하고 두 파일을 다시 열어 문단·셀의 내용과 머리말의 종류·적용 범위를 검사한다. 표는 두 번째 쪽에 표시되어야 한다. 다시 연 파일에서 PDF를 만들고 Poppler로 용지 치수, 머리말 반복, 본문 순서, 셀 텍스트, 두 형식의 텍스트와 96 DPI 렌더링, 원본 지문을 대조한다.

## 새 A4 합성 문서 결과

2026-11-24 Windows x64 GNU Rust 1.93.1 개발 빌드에서 생성기와 Poppler 검수기가 통과했다. 양쪽 파일을 다시 열었을 때 제목과 본문 44문단, 머리말 한 개와 모든 쪽 적용 설정, 2×2 표의 셀 네 개가 보존됐다. PDF는 두 쪽 모두 595.28×841.86 pt였다. 1쪽은 제목과 번호 01~40, 2쪽은 번호 41~44와 표를 표시했다. 머리말은 각 쪽에 한 번 나왔다. PDF 바이트, Poppler 텍스트와 96 DPI PNG가 형식별로 일치했고 PNG 두 쪽에서 머리말과 본문의 간격, 한국어 글자 및 표 배치를 눈으로 확인했다. `D2Coding` 대체 글꼴 경고가 있었으며 이번 입력의 텍스트 추출과 육안 검사는 통과했다.

| 작업 트리 안의 증거 | SHA-256 |
| --- | --- |
| `build/task17/a4/a4.hwp` | `93759ede802199e42513b96c6aa8655275375f5c8f65e71685926061a14f8ae0` |
| `build/task17/a4/a4.hwpx` | `cb32d5c36f6e96b38b2b44c44e29f385020040f058d5dc550ed74ec3fefdd107` |
| `build/task17/a4/a4-hwp.pdf`, `a4-hwpx.pdf` | `7eb2c82b5471c16f8862909ada488055bad1a497adfaa78d3d70bfd4ed3d8ae2` |
| `build/task17/a4-comparison/authoring-pair.json` | `83d39421725f15031e203f91f006a61026947b97650688b07afa71bcb330c8d0` |

오류 대조군은 기존 A4·Letter 혼합 코퍼스와 그 전체 PDF를 별도 폴더에 복사해 위 파일 이름으로 실행했다. 검수기는 첫 A4 페이지의 머리말·본문 제목 검사에서 입력을 거절했다. `build/task17/negative-check.log`에 거절 이유가 남았고 성공 JSON은 생성되지 않았다.

## 기존 릴리스 패키지의 CLI 검사

Windows x64에서 기존 `8130bd3d` 패키지와 A4·Letter 혼합 합성 원본 두 개로 `Verify-NativeRelease.ps1`을 재실행했다. `-HwpExpectedPages 2 -HwpxExpectedPages 2 -ProbePage 2`를 사용했다. 패키지 매니페스트 SHA-256은 `7d8a94ef63ebf19fb7779229fe0fea6728c7573caf376db772803c61c6fe6db4`다. 기존 패키지의 CLI가 두 형식을 열고 2쪽을 각각 추출했다. Poppler가 출력마다 1쪽을 읽었고, 범위 밖 요청과 기존 출력 경로를 거절했으며 원본과 패키지 지문을 보존했다. 보고서 `build/task17/existing-release/release-check.json`의 상태는 `AUTOMATED_PASS`, SHA-256은 `9e2e288d2dcbfe36db1e5abad1fc7ab9937bf2afb7a59e10f6c563ff69949cce`다. PDF 출력에는 고정폭 대체 글꼴 경고가 있었다. [매개변수 및 기존 패키지 기록](../../native-editor-release-check.md) · [혼합 용지 입력](nr-07-cli-pdf-poppler.md)

## 실환경 및 최종 통합 검수

| 범위 | 상태와 관찰 | 재착수 조건 및 남길 증거 |
| --- | --- | --- |
| NR-08 · N041 한글 2024 상호 편집 | 미실행. `HWPFrame.HwpObject` 등록과 기본 한컴 설치 위치에서 실행 근거를 찾지 못했다. | 버전을 확인할 수 있는 한글 2024에서 각 원본의 복사본을 연다. 본문 마지막 줄, 표 우하단 셀, 머리말에 영역마다 다른 표식을 넣어 같은 형식으로 저장한다. Jueony에서 사본을 다시 열어 세 표식의 소유 영역, 나머지 본문·셀, 두 쪽의 경계, 머리말 반복을 확인한다. 형식마다 앱 버전, 편집 순서, 원본·사본 SHA-256, 화면과 차이를 기록한다. |
| NR-08 · N042 한글 PDF 및 물리 인쇄 | 미실행. Windows 프린터 레지스트리에서 Microsoft Print to PDF만 보였다. CIM 조회는 액세스 제한으로 실패했다. | 두 앱에서 각 형식을 A4 세로, 100%, 한 장에 한 쪽으로 PDF와 물리 프린터에 출력한다. PDF MediaBox와 본문·표·머리말 위치를 비교한다. 실물에서 용지, 좌우 여백, 머리말과 표의 위치를 mm로 측정하고 드라이버, 인쇄 옵션 및 결과를 기록한다. |
| NR-26 화면 읽기 및 Windows 입력 | 미실행. 관찰 시 Narrator·NVDA·JAWS 프로세스가 없었다. | 최종 앱과 한국어 음성을 설정한 Narrator 또는 NVDA가 있는 전용 Windows 세션에서 키보드로 창, 메뉴, 대화상자, 본문, 셀, 머리말을 탐색한다. 두벌식 조합, 취소, 저장 대화상자에서 편집 영역으로 돌아가는 포커스, 화면 읽기 프로그램이 읽은 이름·역할·상태와 실제 발화를 기록한다. |
| NR-26 · N025~N027 실계정/Agent | 미실행. 이 작업에 연결된 검수 계정이나 모델 사용 권한을 확인할 수 없었다. | 승인된 GPT·Claude·Gemini 계정마다 명시 모델을 고른다. 합성 문서로 조회, 승인된 편집, 취소·실패 후 내용 보존, 자격 증명 오류와 제한 응답을 확인한다. 모델 ID, 상태, 편집 전후 문서 지문과 비밀값을 제거한 오류만 남긴다. |
| NR-26 · R15 통합/설치 | 감독자 지시 대기. | 통합 커밋·엔진·락 파일·패키지 매니페스트 지문을 받고 기존 `Verify-NativeRelease.ps1`과 이 검수를 실행한다. 깨끗한 오프라인 Windows에서 설치·실행·파일 연결·업데이트 후 사용자 데이터 보존을 확인한다. NR-10~NR-25의 기능별 실행 증거를 동일 빌드 지문에 연결한다. |
