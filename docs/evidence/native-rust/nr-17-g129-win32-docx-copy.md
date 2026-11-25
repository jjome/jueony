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
