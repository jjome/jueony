# NR-19 G127 Windows 모아찍기 검수

기준은 `0a5d7f17`이다. 합성 Windows GDI 메모리 장치와 비활성 데스크톱에서 검사했다. 기본 앱의 출력·배치 동작과 공개 CLI 계약은 유지했다.

## 재현

준비된 Windows GNU Rust 1.93.1, LLVM-MinGW, 잠금 오프라인 Cargo 캐시, 준비 엔진을 사용한다. 아래의 `$target`은 격리 Cargo 출력이다. PowerShell 프로세스의 TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE은 새 합성 폴더로 지정한다. 실제 창 검수에는 비활성 Win32 데스크톱을 만들 수 있는 권한이 필요하다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
cargo build --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-doc
$env:JUEONY_G127_OUTPUT = "$run/g127-matrix"
& $testExe --exact print_sink::tests::native_g127_sources_and_memory_sheets --ignored --test-threads=1 --nocapture
$env:JUEONY_G127_PREVIEW_DIR = $env:JUEONY_G127_OUTPUT
& $testExe --exact print_preview::tests::owned_preview_navigates_a_real_two_page_pdf --ignored --test-threads=1 --nocapture
& $testExe --exact print_sink::tests::winrt_color_pages_stream_in_selected_order_through_memory_dc_without_spooling --test-threads=1
& $testExe --exact print_preview::tests::real_winrt_raster_renders_only_the_requested_page_and_validates_boundaries --test-threads=1
./scripts/Verify-NativeG127Pdf.ps1 -Cli $cli -Directory $env:JUEONY_G127_OUTPUT -PdfInfo $pdfInfo -PdfToText $pdfToText -PdfToPpm $pdfToPpm
```

`$testExe`는 Cargo가 보고하는 테스트 바이너리, `$cli`는 같은 기준의 문서 CLI, 마지막 세 인수는 준비된 Poppler 실행 파일의 절대 경로다. `$run`은 작업 트리의 무시 경로이며 `g127-matrix`는 새로 만들어야 한다.

## 비교 범위

- A4와 Letter의 세로·가로를 각각 HWP/HWPX로 저장했다. 각 입력은 쪽별로 고유한 ASCII 라벨 다섯 개와 동일한 문서 여백을 가진다. 저장 후 재열어 여백을 확인했고, PDF 출력과 검사 이후 원본 바이트를 비교했다.
- 합성 GDI에서 실제 PDF WinRT 래스터를 인쇄 작업의 순서대로 스트리밍했다. 승인 범위 1–5쪽에 대해 역순 홀수는 5·3·1, 역순 짝수는 4·2다. 각 조합의 2쪽·4쪽 슬롯 순서, 출력 영역 경계, 마킹 여부 및 마지막 빈 슬롯을 대조했다. 96 DPI 메모리 장치에는 왼쪽 24, 위 32, 오른쪽 47, 아래 53픽셀의 합성 인쇄 여백을 적용했다. 장치 좌표의 원점은 인쇄 가능 영역의 왼쪽 위다. 별도 색상 회귀 검사도 페이지별로 다른 색이 기대 슬롯에 나타나는지 확인한다.
- 실제 Win32 모아보기 창은 각 입력의 3–4쪽 PDF를 열었다. 1쪽 보기, 페이지 이동, A4 세로 2쪽·4쪽 보기, 경계 버튼 및 다시 1쪽 보기로 돌아오는 단계의 그리기 완료를 확인했다. 원본 라벨은 서로 다른 길이로 만들어 WinRT 비트맵의 인덱스와 잉크량을 함께 대조했다. 별도 색상 검사는 모아보기의 4쪽 그리기에서 마지막 두 칸의 흰 픽셀을 확인한다.
- Poppler는 문서용 PDF의 전체 5쪽 및 미리보기용 3–4쪽 라벨 순서와 글자 좌표를 확인한다. 페이지 크기는 포인트 단위로 0.02 이내를 요구한다. 실제 미리보기 용지는 제품 계약상 A4 세로이며 홀짝·역순 선택, Letter와 프린터별 여백은 합성 인쇄 경로에서 검사했다. CLI PDF는 원본 페이지 PDF다. Windows PDF 프린터, 물리 프린터, 스풀러 및 실제 드라이버 출력을 사용하지 않았다.

## 실행 결과

Windows 오프라인 빌드와 표적 시험 4개가 모두 종료 코드 0을 반환했다. 합성 GDI 행렬 32개, 실제 미리보기 입력 8개, Poppler PDF 24개가 통과했다. Poppler가 만든 PNG 16개 중 A4 세로 HWP 첫 미리보기 쪽과 Letter 가로 HWPX 둘째 미리보기 쪽을 직접 확인했다. 텍스트는 예상 위치에서 잘리지 않았다. D2Coding 대체 글꼴 경고가 있었으며 확인 대상으로 만든 ASCII 라벨은 모든 입력에서 추출·획득됐다. 한글 및 수식 출력은 이 행렬의 검증 범위 밖이다.

초기 격리 미리보기 실행은 그림을 모두 확인한 뒤 WinRT가 참조하는 데스크톱의 조기 닫기에서 실패했다. 최종 검수는 제한 시간이 있는 자식 프로세스가 종료할 때 Windows에 데스크톱 핸들을 회수하도록 했다.

- 결과 JSON `build/g124/g127-matrix/pdf-results.json`, SHA-256 `67edb7991e7e4f47887d9929e8b6ef15874495f06195aeb7bb61fd202f579bf6`
- 합성 배치 `build/g124/g127-memory-matrix.log`와 색상 비교 `build/g124/g127-color-memory.log`
- 실제 창 `build/g124/g127-preview-matrix.log`와 색상·빈 슬롯 비교 `build/g124/g127-preview-colors.log`
- 오프라인 빌드 `build/g124/g127-window-matrix-build.log`, `build/g124/g127-cli-matrix-build.log`
