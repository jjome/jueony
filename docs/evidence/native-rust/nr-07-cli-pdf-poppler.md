# NR-07·NR-26 네이티브 CLI PDF 독립 검증

2026-11-24 · Windows x64 GNU Rust 1.93.1 릴리스 · Poppler 26.07.0

## 합성 입력

고정 `rhwp`의 빈 문서에 구역 둘과 다음 짧은 문단을 넣었다. 첫 구역은 기본 A4 세로다. 둘째 구역의 제목과 본문 전에 구역 나눔을 삽입하고 용지를 가로 Letter로 지정했다. 기본 저장 경로의 HWP와 HWPX를 다시 열어 두 구역, 네 문단, 두 쪽을 확인했다.

| 원본 쪽 | 용지 | 첫 문단 | 둘째 문단 |
| ---: | --- | --- | --- |
| 1 | A4 세로 | `첫째 쪽 한글 Alpha One` | `첫째 본문 확인 Beta Two` |
| 2 | Letter 가로 | `둘째 쪽 한글 Gamma Three` | `둘째 본문 확인 Delta Four` |

재생성 순서는 `DocumentCore::new_empty`, `create_blank_document_native`, `insert_text_native`, `split_paragraph_native`, `insert_section_break_native`다. 첫 구역의 둘째 문단 끝에서 구역을 나누고 `set_page_def_native(1, r#"{"width":61200,"height":79200,"landscape":true}"#)`를 적용한다. 첫 구역의 기본 치수는 59,528×84,186 HWPUNIT이고 둘째 구역의 저장 치수는 회전 전 61,200×79,200 HWPUNIT이다. `export_hwp_with_adapter_snapshot_with_report`와 `export_hwpx_native_with_report`의 콘텐츠 손실 보고서가 비었는지 확인한다. 검사 당시 생성기와 검수 스크립트는 `build/rhwp-wrap/native-cli-pdf-poppler-probe/src/main.rs`와 `build/rhwp-wrap/native-cli-pdf-poppler-probe/verify.py`에 보존했다.

## 독립 검수 결과

실제 `jueony-doc.exe export-pdf`로 각 원본을 `1`, `2`, `1-2` 범위로 내보낸 PDF 여섯 개를 확인했다. PDF가 생성된 뒤 Poppler에서 그 파일을 다시 열어 검사했다. 같은 범위는 HWP와 HWPX에서 PDF 바이트가 일치했다. [CLI 출력 계약](../../../apps/editor-native/.dosa/bin/jueony-doc.md)

| 선택 범위 | PDF 쪽 수 | `pdfinfo -box`가 보고한 물리 치수 | 96 DPI 크기 |
| --- | ---: | --- | --- |
| `1` | 1 | 595.28×841.86 pt | 794×1,123 px |
| `2` | 1 | 792.00×612.00 pt | 1,056×816 px |
| `1-2` | 2 | 595.28×841.86 pt 다음 792.00×612.00 pt | 각각 동일 |

각 PDF 쪽의 MediaBox와 CropBox, BleedBox, TrimBox, ArtBox는 해당 치수와 일치한다. 원점은 `(0, 0)`이고 페이지 회전 속성은 `0`이다. Letter 가로 방향은 PDF의 실제 가로·세로 치수에 반영됐다.

`pdftotext` 기본 추출과 `-layout -enc UTF-8`가 각 쪽의 한글·영문을 표의 문단과 쪽 순서대로 추출했다. 비교할 때 줄 주위의 공백과 연속 ASCII 공백만 정리했다. 보조 파서 pypdf 6.21.4에서도 전체 PDF의 Form XObject에 `/ToUnicode`를 가진 Type0 글꼴을 찾고 같은 네 문단을 추출했다. 96 DPI의 두 합성 페이지 PNG에서 문단이 읽히고 가장자리와 겹치지 않음을 확인했다. 양형식의 텍스트와 픽셀은 같았으며, 부분 PDF의 PNG는 전체 PDF에서 해당 쪽만 렌더링한 이미지와 같았다.

두 원본은 검사 전후 바이트가 같았다. 여섯 PDF의 기존 대상 경로를 재사용하면 오류가 나고 기존 PDF가 그대로 유지됐다. `0`, `2-1`, `3` 요청은 각각 종료 코드 `2`로 거절됐으며 대상 파일이 생성되지 않았다. 이 검사는 합성 가로쓰기 일반 본문을 다룬다. 현재 글꼴 환경에서 `D2Coding` 대체 고정폭 글꼴 경고가 발생했다. 고정폭 텍스트와 수식은 별도 비교 대상이다.

## 재현 명령

고정 Windows GNU 도구와 준비된 `rhwp` 소스를 사용한다. `jueony-doc`의 하위 명령은 각 출력마다 비어 있는 새 경로를 받는다.

```powershell
cargo build --release --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --bin jueony-doc

& $cli export-pdf $source $newPdf 1-2
& $pdfinfo -box -f 1 -l 2 $newPdf
& $pdftotext -enc UTF-8 $newPdf -
& $pdftotext -layout -enc UTF-8 $newPdf -
& $pdftoppm -png -r 96 -f 2 -l 2 -singlefile $newPdf $pngPrefix
```

`pdfinfo`와 `pdftoppm`은 Windows 번들의 Poppler 26.07.0을 사용했다. 같은 버전의 `pdftotext.exe`는 공식 conda-forge Windows 배포본의 SHA-256을 확인한 뒤 작업공간 임시 폴더에 실행 파일만 풀어 번들 DLL과 사용했다. [Poppler 릴리스](https://poppler.freedesktop.org/releases/) · [conda-forge Poppler 배포 원본](https://github.com/conda-forge/poppler-feedstock)

| 파일 또는 작업 | SHA-256 |
| --- | --- |
| HWP 원본 (13,312 B) | `24fc4df9b047bbb28608b0042fddae2d20344b6c60d29e84eb66915680e3a731` |
| HWPX 원본 (9,509 B) | `f41a0ec75a6593ca5ac4357add778b351c938aef35b30f4fa7cbee914b687ed2` |
| `1` PDF | `445878e4972b491a8383d3abb5ff48958cab9bef57c9ee2f3acc9898bdb88dc1` |
| `2` PDF | `311292572397b9c7acf2364c1df7c07ef8b778648d740cf3494dc15b220f07b6` |
| `1-2` PDF | `bc4818624c12f1a6bfdea877dae9a22b83d000fd0601fbb5c603ac02b5be97f0` |
| `jueony-doc.exe` | `a8e3206c0af2e1c830b35bedcb86a2fcce947af74994d0f8b3cab57fe56b871c` |
| `poppler-26.07.0-h6618ce5_3.conda` | `3fdbb4caf50ecae4fa447cb7a7d6d5b521a39ae8d4de4f6565e0ce9cd6d7f903` |
| `pdftotext.exe` | `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f` |
| `build/rhwp-wrap/native-cli-pdf-poppler-probe/verify.log` | `7d98f6138051ec069ae6e1ea881a5e37cee0e581a3336236a94dc8871cc8e24e` |
