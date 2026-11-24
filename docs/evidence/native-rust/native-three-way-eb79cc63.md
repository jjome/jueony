# Windows 세 기능 통합 · eb79cc63

`eb79cc63`에 02의 Windows 검증 고정 `6671db3b`를 병합했다. 검증 제품 트리는 `68562970980bfa862d373c0b9a062d0ef9b0889a`다. 공유 진행표는 `eb79cc63`과 같다.

| 범위 | 입력 | 적용 |
| --- | --- | --- |
| G092 글상자 정렬·원본 정상 회귀 | `03929663` | `53a7f10a` |
| N014 글상자 선택 재시작 복원 | `1a697b2a` | `d301c891` |
| G124 병합·한 칸 표 검사 | `280defe6` | `68562970` |

`story_dialog.rs`, `view_preferences.rs`, `window.rs`, `window_document_view.rs`의 충돌을 해결했다. 누름틀·본문 각주·미주가 쓰는 `edit_tracked_single_line`을 글상자에도 사용하고 선택의 저장 범위와 소유자는 각각 유지했다. 두 후보가 변경한 `objects.rs` 및 Preview는 자동 병합됐다. 기존 G117 확인 후 자르기와 A027 빈 구역은 02 검증 기준에서 이어받았다.

## 검증 범위

래퍼의 같은 형식 목록 속성·정렬 보존 검사가 통과했다. 진단 출력 `reserved HWP bits 0x10060 -> HWPX 0x0, alignment="Top", known=true`는 교차 형식에서 예약값이 보존되지 않는 기존 현상을 보여 준다. 정상 회귀와 선택 복원만 이번 후보에 포함했다.

앱 표적 25개와 별도 G124 1개, 래퍼 1개가 통과했다. 글상자 정렬 픽셀과 같은 형식 재열기, HWP/HWPX 글상자 선택 재시작 및 다른 탭·파일·업무 소유 범위, 누름틀·미주·머리말, G117과 빈 구역, 표 속성, 혼합 PDF/DOCX/XLSX 승인과 N045를 함께 확인했다. G124에서는 양형식의 병합 셀 다섯 곳과 한 칸 표를 클릭하고 캐럿·탭 복원·읽기 전용 CLI 검사를 확인했다.

일반 Windows 릴리스는 종료 0으로 편집기·문서 CLI·업무 CLI를 만들었다. 전체 오프라인 Cargo도 종료 0, **57개 타깃에서 432건 통과, 실패 0건, 기본 제외 28건**이었다.

| 로그 | SHA-256 |
| --- | --- |
| `release.log` | `663f3e4012c59c4173cb54b3abd897dada9dc1fbdd5c4af0f8673e3b30ae6111` |
| `cargo.log` | `8282533a398b83129ef7d5044340fd56c523031deca4fa3defb705461442bf87` |
| `win32-status.log` | `ab691d8c2363cacdd307eaaebb570749313342ff2d2e261785d95ca48b7e672f` |
| `wrapper.log` | `63e201f73fa1b6768e897005bf4fb0d114fcfb48c085b6ac7b5ad84f5f2a978f` |
| `g124/test.log` | `b56e0d94928ac785c2dfb672ff000354bd25349e5909a09760039e964dc99834` |

## 재현

Windows GNU Rust 1.93.1과 LLVM-MinGW를 사용했다. 고정 엔진 `51a97fdb577378f1`의 254개 패치 해시가 일치했다. 실행 파일 및 폐기 프로필, 로그는 `build/rhwp-wrap/integrate-2349`에 있다. 앱 시험은 `native-isolated-desktop-tests,model-loopback-tests`로 빌드했다.

```powershell
$qa = 'build/rhwp-wrap/integrate-2349'
$env:JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD = '1'
foreach ($filter in Get-Content "$qa/filters.txt") {
    & "$qa/editor.exe" $filter --include-ignored --test-threads=1 --nocapture
}
& "$qa/wrapper.exe" textbox_vertical_alignment_bits_survive_native_save --test-threads=1 --nocapture
$common = '--release','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/native-six/cargo-target'
cargo build @common --bins
cargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

필터마다 새 프로세스, 전용 `LOCALAPPDATA`, `APPDATA`, `USERPROFILE`, `TEMP`, `TMP`를 썼다. 혼합 PDF/DOCX/XLSX에는 검증된 로컬 Poppler의 `JUEONY_PDFTOTEXT`를 지정했다. G124는 `scripts/New-NativeAdministrativeSelectionFixture.ps1 -Output $env:JUEONY_G124_FIXTURE`로 합성 HWPX를 만들고 `JUEONY_G124_CLI`를 같은 릴리스의 `jueony-doc.exe`, `JUEONY_G124_OUTPUT`을 새 출력 폴더로 지정해 `native_administrative_merged_and_single_cell_selection_is_read_only`를 실행했다.

실제 사용자 설정·키·클립보드, 외부 공급자, 물리 입력·IME와 독립 한컴 한글은 사용하지 않았다.
