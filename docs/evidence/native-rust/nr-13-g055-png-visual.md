# NR-13 · G055 두 쪽 PNG 배경 시각·인쇄 검수

기준 `24369ef1`. 한 구역의 두 쪽, 12×12 RGB PNG와 각 쪽의 서로 다른 본문 문구를 합성했다. 같은 내용을 HWP와 HWPX로 열어 일반 파일 메뉴 등록과 동일한 승인 함수를 대조했다. 파일 선택기의 실제 COM 선택·취소는 시험 전용 Shell 클라이언트로 따로 실행했다. 승인 테스트는 응답만 주입하며 로컬 파일 읽기·해시·리비전·저장·Undo와 HWND 다시 그리기는 실경로를 사용한다.

화면 경로가 사용하는 Direct2D 배경 페인터를 메모리 DC에서도 실행해 가운데 픽셀과 바깥 픽셀을 읽었다. HWP/HWPX 첫 쪽은 가운데 RGB `123,61,227`, 바깥은 흰색이다. 뒤 쪽과 Undo 후에는 두 위치가 흰색이다. 저장 후 페이지 트리, 두 쪽의 본문, PNG SHA 및 원본 파일도 대조했다. 제품 변경은 검수와 HWND가 동일한 페인터를 공유하도록 그리기 코드를 이동한 것이다.

같은 합성 PDF를 별도 프로세스에 전달해, 프린터 대신 기존 Windows 인쇄 워커의 `print_raster::render_pages`를 300 dpi에서 실행했다. 첫 쪽의 가운데 PNG에 해당하는 범위만 바뀌고 뒤 쪽 및 Undo의 두 쪽이 원본 BGRX 바이트와 동일함을 검사한다. 기존 단색의 두 쪽 적용 및 PNG 덮어쓰기 거절도 동일 원본의 별도 분기에서 검사한다. 두 번째 쪽만 선택한 PDF에는 이미지 자원이 없어야 한다.

설치된 Poppler `pdftoppm`으로 같은 PDF를 96 dpi PPM으로 독립 래스터화했다. Windows에 설치된 한국어 OCR이 Poppler의 본문 크롭을 읽었다. PDF 내장 텍스트 객체 추출은 준비된 Poppler에 `pdftotext`가 없어 실행하지 않았다.

## 재현

컴파일과 대상 테스트는 Rust 1.93.1 Windows GNU 및 기존 준비 의존성으로 실행했다. 아래 PowerShell에서 관리되는 로컬 빌드 폴더를 준비한 뒤 실행한다. 격리 데스크톱 생성 권한이 필요하다.

```powershell
$env:JUEONY_G055_VISUAL_OUTPUT = (New-Item -ItemType Directory -Force build/rhwp-wrap/g055-visual).FullName
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_first_page_png_background -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_png_windows_print_raster -- --ignored --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_background_png_picker_selects -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests direct2d_blends_pixels -- --test-threads=1
./docs/evidence/native-rust/verify-g055-png-visual.ps1 -Artifacts $env:JUEONY_G055_VISUAL_OUTPUT
```

외부 URI, 실사용자 파일, 실제 인쇄 큐·물리 장치는 사용하지 않았다. 전체 Cargo 회귀와 실제 사용자 데스크톱 캡처, 독립 한글 비교는 미실행이다.

## 독립 래스터 결과

두 형식 모두 794×1123px였다. 처음과 편집 후의 첫 쪽에서 달라진 픽셀은 가운데의 169개였으며 좌상단 `(390, 555)`, 우하단 `(402, 567)`의 사각형에 들어갔다. 가운데 RGB는 `123,61,227`이었다. 뒤 쪽과 Undo의 두 쪽은 원본 PPM의 SHA-256과 같았다. 기존 단색은 두 쪽의 가운데에서 RGB `240,224,193`을 채널당 1단계 허용 오차로 대조했다. OCR은 두 형식에서 `FIRST PAGE TEXT`와 `SECOND PAGE TEXT`를 각각 읽었다.

측정과 합성 PDF·래스터·크롭은 worktree의 `build/rhwp-wrap/g055-visual/` 아래에 있다.

최종 Windows 검사에서 PNG 승인·HWND/메모리 Direct2D, 파일 선택기, Windows 인쇄 래스터, 기존 그림 픽셀·클립·캐시, 메뉴 ID, 인쇄 범위가 통과했다. HWND/Direct2D와 WinRT 인쇄 래스터를 한 시험 프로세스에서 실행한 초기 검수는 단언이 통과해도 종료 상태가 `0xC000000D`였다. 최종 검수는 동일 PDF로 프로세스를 분리했으며 두 실행 모두 0으로 종료했다. 제품 인쇄 경로는 수정하지 않았다.
