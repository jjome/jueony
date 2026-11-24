# G127 모아찍기 PDF 사본

기능 기준은 `d7d7deb924feb9f8cce30c34ee01d4c56969a975`이다. Win32의 **인쇄 미리보기 → 2쪽씩 또는 4쪽씩 → PDF 사본**은 미리보기의 용지와 슬롯 배치 함수를 공유한다. 원래 문서가 A4 또는 Letter 세로·가로여도 모아찍기 결과 용지는 미리보기와 같은 A4 세로다. 원본 페이지의 종횡비를 보존하고 마지막 시트의 빈 슬롯에는 이미지를 쓰지 않는다. 파일 메뉴의 기존 PDF 내보내기와 1쪽 미리보기에는 변경이 없다.

사본은 192 DPI WinRT 래스터를 손실 없이 압축한 PDF다. 원본 페이지 PDF의 검색 가능한 텍스트는 파일 메뉴의 기존 내보내기로 얻을 수 있다. 파일 선택 취소는 작업을 시작하지 않는다. 경로가 확정된 뒤에는 백그라운드 작업이 생성 완료한 바이트를 기존 새 PDF 파일 쓰기 경계에 전달한다. 그 경계가 기존 파일 보호와 쓰기 검증을 맡는다.

## 재현

고정 Rust 1.93.1, llvm-mingw 20261117, Windows GNU 오프라인 캐시와 준비 엔진 `14adbbf83c779371`을 사용한다. 준비 매니페스트의 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`이다. 기준의 엔진 패치 255개의 이름과 SHA-256을 대조했다. Windows 검수 빌드에만 메뉴 ID 충돌 보정 `ff477bdc65f9fa9b0dd056b67cb1cdee18892417`의 `document_menu.rs`를 사용한다. 해당 파일은 기능 커밋과 분리한다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked --target x86_64-pc-windows-gnu --jobs 2 --bin jueony-editor-native --features native-isolated-desktop-tests --no-run
$env:JUEONY_G127_OUTPUT = $newSyntheticMatrixDirectory
& $testExe --exact print_sink::tests::native_g127_sources_and_memory_sheets --ignored --test-threads=1 --nocapture
& $testExe --exact print_preview::pdf_copy::imposed_pdf_preserves_order_stock_and_blank_slots --ignored --test-threads=1 --nocapture
& $testExe --exact print_preview::tests::owned_preview_navigates_a_real_two_page_pdf --ignored --test-threads=1 --nocapture
```

기존 G127 지침과 같이 프로세스 전용 합성 TEMP·TMP·USERPROFILE·APPDATA·LOCALAPPDATA와 비활성 데스크톱에서 실행한다. 마지막 시험은 색상 합성 PDF로 Shell 저장 선택과 취소를 검사하므로 `JUEONY_G127_PREVIEW_DIR`을 설정하지 않는다. 이 경로에는 물리 프린터나 스풀러 작업이 없다.

같은 세 시험을 한 번에 실행하려면 `./docs/evidence/native-rust/nr-19-g127-pdf-copy-run.ps1 -Binary $testExe -Output $newIsolatedRunDirectory`를 사용한다.

## Windows 실행 결과

오프라인 잠금 Windows GNU 빌드와 격리 표적 3개가 통과했다. 기존 합성 GDI 행렬 32개도 통과했다. 새 사본 16개는 5쪽 HWP·HWPX와 A4·Letter 세로·가로 원본을 모두 포함했다.

| 사본 모드 | PDF 시트 | 마지막 시트 점유/빈 슬롯 | 결과 용지 |
| --- | ---: | ---: | --- |
| 2쪽 | 3 | 1 / 1 | A4 세로, 595.276 × 841.89 pt |
| 4쪽 | 2 | 1 / 3 | A4 세로, 595.276 × 841.89 pt |

WinRT 재열기와 슬롯별 래스터 검사로 1–5쪽 순서, 마지막 빈 슬롯, 출력 시트 경계를 확인했다. 사본 쓰기 재시도는 기존 결과를 보존했고, 원본 HWP/HWPX는 바이트 단위로 유지됐다. 실제 모달 미리보기에서는 2쪽 모드의 Shell 취소가 파일·작업을 만들지 않았고, 4쪽 모드의 저장 수락이 새 PDF를 만들었다. Poppler에서 16개 사본의 크기와 시트 수를 대조했고, A4 세로 HWP 2쪽 사본의 첫 시트와 Letter 가로 HWPX 4쪽 사본의 마지막 시트를 PNG로 렌더링해 배치와 빈 칸을 직접 확인했다.

초기 빌드는 파일 오류 타입의 표시 구현을 잘못 가정해 실패했다. 예비 검사에서는 축소 문자의 밝기 기준과 문서 전용 Shell 시험 선택기를 수정했다. 최종 검수는 그 보정이 들어간 동일 바이너리를 사용했다. D2Coding 경고가 있었으며, 이 행렬의 ASCII 외 한글·수식 출력 품질과 장문 사본 처리량, 전체 Cargo 회귀는 미검증이다.

원시 로그는 `build/rhwp-wrap/g127-pdf`의 `build-final.log`와 `final` 아래에 있다.

| 산출물 | SHA-256 |
| --- | --- |
| 시험 바이너리 | `c535ab567608f44e7e8275d9fada3b29fd4104d6a65761ff661880f62e01c93f` |
| 오프라인 빌드 로그 | `61dc6f03c85351b03ac33a7040ea7eff4740dc3ac75d42577fd9a8e0b7d316d0` |
| 합성 GDI 로그 | `adf9a2a55870994144e05cf3d3eeed9f7d4ef22927cdc1330ac4c547dc02e910` |
| PDF 행렬 로그 | `e62a57ac2dddbf0042edd9421564b4a15c9b58692cbd7c4a3f1b6cb77ec08fd6` |
| Win32 미리보기·Shell 로그 | `c34dda7e2a1951b684a578d7bec5602bb73a37a38bfe5fd686f67700b0359661` |
