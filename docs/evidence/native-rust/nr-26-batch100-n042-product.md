# NR-26 100차 N042 제품 PDF Windows 검수

고정 후보 `1a9deef40458748e2979f5f9a330ba652a567135`, 트리 `659379b21df018723ffef15ce655bb271ccce68d`, 제품 포트 `16da6489ade04ee1cf49b35fc563f617548238fc`. 준비 영수증 SHA-256 `1bdf68a39b64aa3527700f0855284fcbce9ce0d4993d51e6431049208178a14b`를 확인했다. 공식 257 `ccf528d99a449241` 매니페스트 아래의 2,118개 파일과 별도 검수용 제품 오버레이 2,118개 파일을 각각 준비 인벤토리와 대조했다. 변경 여섯 파일의 제품 오버레이 SHA-256은 `f25263d171009c8437c7f11d960ad1b8da22a9d6b2d8ccaa291ca9576c78eaf7`이며 배포 준비 신원과 별개다. 추적 CLI는 새로운 사본에 추적 패치까지 적용한 입력을 사용했다.

Windows GNU release locked/offline/jobs 1과 기존 단일 mutable target으로 일반·격리 전체 타입, 제품 앱 시험과 실제 CLI 링크, 래퍼 시험 링크가 모두 종료 0이었다. 각 exact는 등록된 한 건을 실행하고 통과했다.

- 앱 `native_pdf_flow::n042_export_and_print_worker_input_share_the_pdf_in_both_formats`가 HWP/HWPX 저장, 인쇄 worker 입력, 미리보기 6개를 수집했다. 실제 `jueony-doc export-pdf` 2개를 더해 총 8개 모두 공식 baseline 및 hidden 대조를 포함한 `--product-output` oracle을 통과했다. CID·ToUnicode·텍스트 행렬·두 추출기의 위치 검증과 144·288 DPI 가시 색 및 인접 획 검증을 각각 통과했다. 모든 후보 PDF SHA-256은 `74022453661076bc3f1b0596cd68a3d58eeda203ba38cfe2a796005eba208d78`이며 baseline은 `ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef`였다.
- 래퍼 `owned_color_print_preserves_noneligible_pdf_and_page_order`는 일반·표·링크·두 쪽 역순의 기존 PDF 바이트 대조를 통과했다. 별도 합성 PNG HWP/HWPX도 공식 CLI와 제품 오버레이 CLI의 PDF 바이트가 일치하고 두 출력 각각 이미지 객체 1개였다. 최초 PNG 검사에서 `pdfimages`를 찾지 못해 새 출력 경로의 pypdf로 이미지 개수까지 확인했다.
- 별도 추적 CLI는 HWPX 표식이 vendor까지 도달해 `N042_TEST_VENDOR decision=unsupported-color`를 정확히 한 번 기록했다. 공식 CLI로 먼저 봉인한 PDF와 추적 후보 PDF는 각각 종료 0이고 SHA-256 `61570200869f7f2889eb06a6b78b217f3a4c097dd3183928a3e7c7818c5e7e88`로 일치했다. 최초 실행기의 PowerShell 표식 검색 인수 오류는 보존했다. 원래 stderr에 `-LiteralPath`와 `-Pattern`을 적용하고 기존 두 PDF에 oracle을 실행해 종료 0을 확인했다.

공식 준비본과 제품 오버레이 각각의 전체 인벤토리, 준비 영수증의 합성 입력 7개, #99 보호 증거가 전후 일치했다. 최초 전체 로그 해시 수집은 자신이 쓰고 있던 리디렉션 로그와 충돌했다. 빌드를 다시 실행하지 않고 리디렉션 없이 다시 수집해 종료 0이었다. 실제 프린터 호출은 없었다.

양성 출력과 렌더 기록 75개는 `build/nr26/preserved-batch100-n042-matrix`, 대조군 명령·PDF·로그 104개는 `build/nr26/preserved-batch100-n042-controls`에 지문 대조 후 보관했다. 대조군 `verification-receipt.json` SHA-256 `62dd137d30ccaff59bc5639148ad704b727c1caee6e11dd1d9aa85e5a2be9a07`.

| 증거 | SHA-256 |
| --- | --- |
| product tar | `5770b842c093b12261dd82f41a48a9d32a339b7fb56de8b70303a4271eddca7d` |
| 8개 matrix 결과 | `e2ea5227b56f941634c0c2638c857c9a01e4d19a9c1c5cd1d08a9ca1e0d3d8f2` |
| 제품 CLI 보존 EXE | `7bf163510727c35f663aca4ec508c7206a70e0f56f9dd2382cea3100b80b7024` |
| 공식 전후 인벤토리 | `c8c560867b27e59f6cfbc1aeb90a265f9c75e97e83e89c03a8f8f6f147318f35` |
| 제품 오버레이 전후 인벤토리 | `ace8a59e16606670d3c44a9c4c7faa7692d4a1ce781ee225229cd8136141cc4a` |
| vendor marker 원시 stderr | `77fcda517958ea4708ef4ceaa955bcd5425de11f45837ef46bfa73b1c2c06679` |
| PNG 대조 | `9a688901684a52debdc9365a0559053ed2b829cfba164d7d57ba40972a22ad87` |

## 정규 로컬 엔진 준비 대조

후보 `622b6dd2884d73b6ae1614b090c06b8662af4dd2`는 검증한 제품 오버레이를 Jueony의 기존 로컬 패치 목록에 등록한다. 깨끗한 기존 핀 `1a76570e833917d15817415a53c09ad61ab3203f`의 객체를 로컬 읽기 참조로 사용해 독립 사본에서 `Build-DocumentEngine.ps1 -PrepareOnly`를 실행했다. 새 준비 ID `bc7528ec27af3a28`과 258개 패치를 확인했다. 새 매니페스트 SHA-256은 `d7bc87b768f4564cd515e2c1bd19cb04301813a932e59514595370046a5a88f2`다. 매니페스트를 제외한 2,117개 파일의 경로와 SHA-256이 100차 제품 입력과 모두 일치했다. 기존 업스트림 핀과 257 준비본은 유지됐다.

101차 교정 소스 `852255e3908964722f99b0c7ea646a6aea19f1f7`에서 정규 준비본으로 일반·격리 전체 타입 검사와 앱·Windows 라이브러리·PDF 시험 링크에 성공했다. 같은 앱 exact를 다시 실행해 저장·인쇄 입력·미리보기의 HWP·HWPX PDF 6개가 모두 100차 결과와 같은 SHA-256임을 확인했다.

로컬 작업 저장소에서도 `Build-RhwpWrap.ps1 -Action Prepare -Component Editor -Offline -Jobs 1`을 실행했다. 기본 래퍼 준비 경로에 ID `bc7528ec27af3a28`과 258개 패치가 표시됐다. 이전 준비본은 같은 빌드 폴더에 별도로 보관했다.
