# NR-26 0d3a8d4a 페이지 나누기 및 표 구조

작업 17 · NR-08·NR-26 · R15/N041 · 2026-11-24

기준 커밋은 `0d3a8d4a7ad1994925a66c06b0670c08adeec841`이다. Git 아카이브의 커밋 ID를 확인했고 SHA-256은 `361182b3e82fb6f18e6ca40cce37877a793bd3f8cc3a61c0bb49a5dd7f319e53`이다. 작업 17의 기존 캐시와 비교하여 엔진 준비 스크립트·패치·Cargo 잠금 파일이 동일함을 확인했다. 엔진 소스 ID는 `1bf746d86ab660f6`이며, Windows x64 GNU Rust 1.93.1로 이 아카이브의 래퍼·라이브러리·CLI를 작업 트리의 독립 경로에 빌드했다. [기존 검사 환경과 아카이브 명령](nr-26-ae5f0b50-checkpoint.md#재현)

## 페이지 나누기

빈 문서에서 한 문단을 작성해 HWP와 HWPX로 저장하고 두 원본을 각각 열었다. `앞쪽 Alpha`와 `다음쪽 Bravo` 사이에서 페이지를 나눴다. 두 형식에서 편집 전 두 텍스트는 1쪽에 있었고, 삽입 뒤에는 각각 1쪽과 2쪽에 있었다. 삽입 영수증은 둘째 문단의 바이트 0을 가리켰으며 캐럿의 위치는 2쪽이었다. Undo로 1쪽과 원래 삽입점의 캐럿을 확인하고, Redo 및 사본 저장·재열기에서 2쪽과 캐럿 배치를 확인했다. 원본 파일의 전체 바이트는 유지됐다.

`wrapper-tests.exe rhwp::page_break::tests --test-threads=1`은 3건 통과했다. 일반 Enter와의 차이, 빈 문서·문단 끝·기존 나누기, 잘못된 UTF-8 경계 및 실패 이후 두 인코딩의 보존을 포함한다.

## 직접 표 병합·분할

한 쪽짜리 2×2 표에 합성 텍스트 세 개를 배치했다. 두 형식에서 첫 행을 병합한 결과 직접 셀 두 개와 가로 두 칸을 덮는 병합 셀 하나가 표시됐다. 병합 사본을 저장하고 다시 열어 같은 구조를 확인했다. 분할 후 네 개의 직접 셀이 돌아왔으며 Undo/Redo와 분할 사본 재열기에서도 구조와 텍스트 세 개를 확인했다. 원본 파일의 전체 바이트는 유지됐다.

## 독립 파일 검사

`Verify-NativeCheckpointEdits.ps1`은 `AUTOMATED_PASS`였다. Poppler가 각 형식의 변경 전 PDF 1쪽에서 두 표식을 읽었고, 변경 후 PDF에서는 첫 표식을 1쪽, 둘째 표식을 2쪽에서 읽었다. CLI가 양형식의 원본·병합본·분할본에서 직접 셀 수 4→2→4를 보고했다. HWPX의 `Contents/section0.xml`은 병합본에 2×1 셀 하나와 1×1 셀 둘, 분할본에 1×1 셀 넷을 담았다. 별도 파일 검사는 원본·사본·PDF와 CLI 지문을 검사 전후 대조했다. PDF 생성 로그에는 `D2Coding` 대체 글꼴 경고가 있었고 이 문서의 텍스트 추출은 통과했다.

| 증거 | SHA-256 |
| --- | --- |
| `build/task17/0d3a8d4a/cases-report/checkpoint-edits.json` | `06c1012128bef8dd056fa8f27a6f2c9a945656aa2de744de6e53fd429f6e6b1f` |
| `exact/jueony-doc.exe` | `d2a5fc040bf494d8f9c8ac88cc06fca68d5d0e4ac1b76419a4804803fb70c3ed` |
| `exact/edit-cases.exe` | `c26642787c862ec09286c299f2f9a874c1e7883deeeab8cdcc240af66a30d7b4` |
| `exact/edit-cases-final.log` | `0aa2ac97bc386f946ace0def726ad9d7c47f09ef2ae1bcdd0f8b970af3907bc3` |
| `exact/page-break-wrapper.log` | `4f545268a8f7ca30f4b04f4ae45835a5e2a62dd6a791549daeda11c4cd159cf9` |

## 재현

앞서 기록한 체크포인트 아카이브·빌드 명령에서 기준 SHA와 경로를 위 값에 맞게 바꾼다. `$build`는 CLI와 래퍼 테스트가 있는 독립 출력 폴더, `$cache`는 작업 17의 Cargo 개발 타깃, `$rustToolchain`과 `$mingwBin`은 준비 도구의 절대 경로다. Poppler 도구 경로와 DLL 검색 경로는 이전 코퍼스 검사와 같다.

```powershell
$target = 'x86_64-pc-windows-gnu'
$env:LIBRARY_PATH = "$rustToolchain/lib/rustlib/$target/lib/self-contained"
$env:PATH = "$mingwBin;$env:PATH"
$env:TEMP = "$build/tmp"
$env:TMP = $env:TEMP
$blake = (Get-ChildItem "$cache/$target/debug/build/blake3*/out" -Directory).FullName
& "$rustToolchain/bin/rustc.exe" --edition=2024 --target $target -Cstrip=debuginfo `
  "-Clinker=$mingwBin/x86_64-w64-mingw32-gcc.exe" `
  -L "dependency=$cache/$target/debug/deps" -L "dependency=$cache/debug/deps" `
  -L "dependency=$build" -L "native=$blake" `
  --extern "jueony_editor_native=$build/libjueony_editor_native.rlib" `
  scripts/native-verification/checkpoint_edit_cases.rs -o "$build/edit-cases.exe"
& "$build/edit-cases.exe" build/task17/0d3a8d4a/cases-final
& "$build/wrapper-tests.exe" rhwp::page_break::tests --test-threads=1
& ./scripts/Verify-NativeCheckpointEdits.ps1 -CaseDirectory build/task17/0d3a8d4a/cases-final `
  -Cli "$build/jueony-doc.exe" -PdfInfo $pdfInfo -PdfToText $pdfToText `
  -OutputDirectory build/task17/0d3a8d4a/cases-report
```

## 실환경 상태

한글 2024는 조회만 수행했다. `HWPFrame.HwpObject` 등록, 32·64비트 `App Paths`, 기본 한컴 설치 경로와 `PATH`에서 한글 실행 근거를 확인하지 못했다. 한글 2024 상호 편집과 저장, 데스크톱 UI·IME, 물리 인쇄, 실계정과 최종 출시는 `NOT_RUN`이다.
