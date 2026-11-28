# NR-19 / NR-17 G129 Windows Word 가져오기

기준은 `71ab6d9a95cabef37ec7804668428fae79d6892c`다. 파일 메뉴의 `Word 문서를 HWPX 텍스트 사본으로 가져오기`는 DOCX 선택, 읽기 전용 사전 검토, 새 HWPX 대상 선택, 명시 승인 순서로 동작한다. 승인 창은 원본과 새 대상, 본문 문단 수, 원본 SHA-256, CLI와 동일한 손실 목록을 제시한다. 기본 응답은 거절이다. 승인 뒤 공유 포트가 원본 지문을 다시 확인하고 기존 대상을 덮어쓰지 않는 저장을 사용한다. 저장한 경로는 별도 탭에서 연다.

정규 HWP/HWPX 열기와 PDF/OCR 경로는 유지한다. 새 파일 메뉴 ID는 `1801`이다. DOCX CLI는 공유 DOCX 모듈을 호출하고 기존 오류 타입과 JSON 형식을 유지한다. 엔진 `2d33cc40da36477e`의 패치 256개 해시로 준비 소스를 검증했다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:TEMP = (Resolve-Path build/g129/profiles).Path
$env:TMP = $env:TEMP
$check = @('test','--locked','--offline','--jobs','1','--target','x86_64-pc-windows-gnu','--target-dir','build/g129/target','--manifest-path','apps/editor-native/Cargo.toml')
cargo @check --features native-isolated-desktop-tests --bin jueony-editor-native docx_import_shell_selection_approval_and_file_races -- --nocapture
cargo @check --bin jueony-doc approved_docx_text_reopens_and_failures_preserve_both_files -- --nocapture
```

격리 앱 표적은 실제 Shell의 원본·대상 선택과 메뉴 명령을 사용한다. 승인 응답은 테스트 경계에 주입해 손실 문구, 거절, 승인 직전 원본 교체 및 대상 선점을 결정적으로 검사한다. 실제 승인 창의 표시나 버튼 클릭은 이 표적에 포함되지 않는다.

격리 Windows 앱 표적과 기존 CLI 변환 표적이 각 1건 통과했다. 같은 앱 바이너리에서 메뉴 ID와 기존 파일 선택 단위 검사도 5건 통과했고 대화형 PNG 검사는 제외됐다. 링크는 2GiB 가용 메모리 대기 실행기를 사용했다. 로그는 build/g129/window.log, build/g129/cli.log, build/g129/menu-open.log에 있다.

## 실제 Win32 승인 창

통합 기준 `0c823211702f47d19d537be734ed21b6db34f4ae`에서 동일 표적을 사용한다. 테스트 관찰 스레드가 격리 데스크톱에 붙어 편집기 HWND가 소유한 `Word 텍스트 사본 검토` 창의 텍스트를 읽고 실제 아니요·예 버튼을 호출한다. 양쪽에서 표시된 손실 목록이 같은지 확인하고, 거절 시 대상이 생기지 않으며 원래 HWPX 탭과 175% 보기가 유지되는지 확인한다. 승인 시 별도 탭과 HWPX 재열기를 검사하고 원래 탭으로 돌아가 파일 바이트와 보기를 비교한다. 합성 DOCX 원본과 선점된 대상 보존은 기존 단언으로 확인한다. 원본 교체·대상 선점의 타이밍은 기존 승인 주입을 사용한다.

Windows GNU 오프라인 격리 표적 1건 통과. 새 프로그램 코드는 없으며 기존 시험 표적과 준비 엔진 2d33cc40da36477e/256을 사용했다. 링크는 가용 메모리 2GiB 대기 실행기를 사용했다. 로그는 build/g129/approval-hwnd.log다.

## 정규 263의 가져오기 승인 회귀

147차 앱에서 기존 DOCX 가져오기 시험을 다시 실행했다. 파일 선택 취소와 승인 거절, 원본 교체와 대상 선점, 승인한 HWPX 사본의 재열기, 기존 문서의 탭·보기와 원본 바이트를 확인했다. 지정 표적 `docx_import_shell_selection_approval_and_file_races`는 부모·격리 자식 각각 실제 1건, 종료 0이었다. 같은 빌드의 DOCX 변환 소스는 통합본과 일치한다. 새 RGB 구간은 별도 통합 표적에서 확인했다. [직접 색상 검증](nr-19-dfd31c67c-g129-docx-direct-italic.md#147차-정규-263의-직접-rgb-글자색)

정규 263 `1963b6163b2aa344`, 봉인 EXE SHA-256 `9ae76b602f23d820e43bf435281f56ae1ded76c9b25c3295804f77477254feb9`, 원시 `build/nr26/g129-b147-native-ui/approved/result.json` SHA-256 `10103ac1089212ac63a57c05c03f740049513935a5b883bec22e5c24662c7786`.

## G129 네이티브 구현 완료 범위

- Word 사본의 파일 선택과 손실 안내, 승인과 새 탭을 실제 창에서 확인했다. 정규 설치 CLI의 2×2 표와 앞뒤 본문이 있는 HWPX를 별도 프로세스에서 재열었다. [설치본 DOCX](nr-26-5583959d-installed-docx-n016.md)
- PDF 텍스트 사본은 가운데가 빈 세 쪽의 텍스트와 쪽 순서를 보존했다. 실제 메뉴와 CLI에서 취소, 원본 교체와 기존 대상 보존, 같은 형식 출력 재열기를 확인했다. [PDF 텍스트 검증](nr-17-g129-pdf-file-menu-80ce5841.md#검증-결과)
- 설치 편집기의 선택 OCR에서 한국어 합성 스캔을 검토하고 별도 HWPX 탭으로 열었다. 새 프로세스의 본문과 원본 보존을 확인했다. [설치본 OCR](nr-17-g129-installed-ocr-26b3b61d.md)

기존 실행 기록을 기능의 완료 범위와 대조해 네이티브 구현을 완료로 반영했다. 독립 한글 열기·출력 검증과 복합 Word 서식은 추가 확인 범위다.
