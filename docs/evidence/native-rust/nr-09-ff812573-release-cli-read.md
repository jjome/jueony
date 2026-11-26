# NR-09 작업 12 · 73쪽 Windows 배포 ZIP 읽기 대조

두 Windows GNU 릴리스 ZIP에서 `package/jueony-doc.exe`와 영수증만 전용 작업트리의 임시 검사 경로에 추출했다. CLI SHA-256을 각 패키지 매니페스트에서 확인했다. 양쪽 모두 준비 엔진 `2d33cc40da36477e` 및 256패치이며 준비 매니페스트 지문은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다.

| 제품 소스 | ZIP SHA-256 | ZIP 안 CLI SHA-256 |
| --- | --- | --- |
| `3d9665aef45ec630011b00b7ab1af358b18b8d13` | `a888ea083ffcdfbfe366e0152bc92597afdb741b03a63f2269f7f548469c5901` | `b171ca6b6889926e292f365ab8e71e0def56b7e2d9ef7818262dcc8e638d8822` |
| `ff812573d3b6a96bac2ac266e7f66f6feb5811e6` | `339f7d360eb4c463ffbd298e3eb68dab75d727ca669b27bd3c2a997dfa1dd57f` | `db004c7ac6a09ec0dd0dbecec6b86c41088666357bf49e5f671897f9eceaab47` |

기존 [73쪽 합성 원본](nr-09-296be759-kit-open.md)은 작업트리 `build/rhwp-wrap/g127-sparse-c214161a`의 두 파일이다. HWP(16,896바이트) SHA-256은 `b1456ea500e6bfba439f826d952986f7a3359028161b1405fa674f217f960a7a`, HWPX(10,525바이트)는 `8789fc18599ce4c5c12cb51f0a98fdf506e51caab51dc7318f29c2f9daf021cf`다. 각 도구 조합 전후 원본 지문이 일치했다.

각 조합에서 다음 명령을 한 번씩 실행했다. HWP는 이전→최신, HWPX는 최신→이전 순서다. `$newPdf`는 격리 폴더의 새 파일이다. PDF는 37쪽 본문을 독립 파서에서 확인하기 위한 임시 출력이다.

```powershell
& $cli inspect $source 1-73
& $cli audit $source 36-38
& $cli inspect $source 37
& $cli export-pdf $source $newPdf 37
& $python -I -B -c 'from pypdf import PdfReader; from pathlib import Path; import sys; pdf=PdfReader(sys.argv[1]); assert len(pdf.pages)==1; Path(sys.argv[2]).write_bytes(pdf.pages[0].extract_text().encode("utf-8"))' $newPdf $newText
```

- 4조합의 CLI 16회와 번들 pypdf 6.21.4의 텍스트 추출 4회 모두 종료 코드 0. 양 릴리스의 `inspect 1-73` JSON이 형식별 바이트 일치했다. 모든 쪽이 793.7066666666667 × 1122.48 DIP, 표와 셀 0개다. 별도 `inspect 37`도 전체 응답의 해당 쪽과 일치했다.
- 36–38쪽 `audit` JSON도 형식별 바이트 일치했다. 관측 이슈와 투영 셀 이슈는 0개였고 결과 잘림은 없었다.
- 37쪽 PDF는 네 조합 모두 1쪽이며 추출 UTF-8 337바이트가 서로 일치했다. 합성 표식은 `G127 BENCH PAGE 037`, 텍스트 SHA-256은 `529160f7ee535ee49af76135f4b37be177b711afd68454b1e0541f69f1f4e53f`다. 37쪽을 제외한 본문 추출이나 픽셀 동일성은 확인하지 않았다.
- 최초 Poppler 시도에서는 기존 `pdftotext`가 Windows DLL 누락 코드 `0xc0000135`로 시작하지 못했다. 설치나 다운로드 없이 기존 pypdf로 대체했다. 기존 엔진의 D2Coding 폴백 경고는 PDF 내보내기 stderr에 보존했다.

공유 링크 기간이므로 CPU·지연 값은 수집하지 않았다. 이 시험은 읽기·투영·표본 텍스트 기능을 검증한다. 편집 응답, GUI, OS 설치, 시스템 클립보드 및 실사용 프로필은 시험하지 않았다. 대상 ZIP이나 main/원격에 쓰지 않았으며 신규 제품 빌드는 없었다.

원시 실행 로그 `build/nr09-release-cli-ab16c2f2b29c4f648deaba620cebf06e/run.log` SHA-256 `73b222ed2fc3b6b6d922bbb52acee9fe4ca20b7d06273754d9e230811fb752a1`. 같은 폴더에 실행별 stdout/stderr, 37쪽 임시 PDF와 추출 텍스트가 있다.
