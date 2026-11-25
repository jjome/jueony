# G129 디지털 PDF 검토 창 검증

기준 `96b804d29452a5b13d5805e1fc47f5c18f659ef2`. 파일 메뉴 `1802`와 07의 합성 3쪽 PDF를 사용한다. 1쪽은 `First page`, 2쪽은 비어 있고 3쪽은 `Last page`다. 준비 엔진 `2d33cc40da36477e`의 패치 256개와 기존 Poppler 26.07.0 실행 파일의 SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`를 확인했다.

DOCX 관찰 하니스에서 창 제목을 매개변수로 받아 동일한 동작을 재사용한다. 편집기 HWND가 소유한 `PDF 텍스트 사본 검토` 창에서 원본 3쪽, 빈 2쪽, 추출 계획 해시, 읽기 순서와 서식·구조 손실 및 OCR 미수행 문구를 대조한다. 실제 아니요와 예 버튼의 경로를 실행한다. 거절은 출력 없이 기존 탭을 유지한다. 승인한 사본은 별도 탭에서 열고 재열어 1·3쪽 본문과 빈 2쪽을 확인한다. 승인 중 원본 변경과 대상 선점은 기존 승인 대역으로만 재현한다. OCR 메뉴 `1803` 및 제품 소스는 변경하지 않는다.

기존 [합성 PDF 생성 절차](nr-17-g129-pdf-file-menu-80ce5841.md)에 따라 PDF를 준비하고 아래 두 환경 변수에는 절대 경로를 넣는다. `TEMP`와 `TMP`는 폐기용 프로필에 둔다.

```powershell
$env:JUEONY_IMPORT_TEST_PDF = (Resolve-Path build/g129/three-pages.pdf).Path
$env:JUEONY_PDFTOTEXT = '<검증된 pdftotext.exe의 절대 경로>'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --target-dir build/g129/target --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native pdf_copy_menu_review_cancel_then_preserve_source_and_new_target -- --nocapture
```

Windows GNU 격리 디지털 PDF 표적 1건과 같은 바이너리의 DOCX 표적 1건이 통과했다. 로그는 build/g129/pdf-approval-hwnd.log 및 build/g129/pdf-shared-docx-current.log다. 합성 PDF SHA-256은 395d07e403b47f84651426ab33d0ebb8fb379345da57b26bd584fab292c28ced이다. 엔진·링커 캐시를 재사용했고 전체 패키지 및 OCR 검사는 실행하지 않았다.
