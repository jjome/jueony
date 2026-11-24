# Windows 다섯 기능 통합 · 88b7f959

기준은 `88b7f959`다. 검증 제품 트리는 `29a1cc488e6584d4ed3207770ee4c653fd6b24e9`다.

| 범위 | 입력 | 적용 |
| --- | --- | --- |
| A050 병합 주 셀 문단 교체 포트 | `7ef89541` | `66112c50` |
| G117 동일 중첩 셀 확인 후 자르기 | `3cbfc3dd` | `5624f8c2` |
| G059 쪽 소유 엔진 조사 | `2ac85f33` | `03501e96` |
| G099 내용 변경 후 특수 선택 보호 | `de3688a0`, `fd694f49` | `37ead272`, `29a1cc48` |
| G088 바탕쪽 위치 레시피 포트 | `f312200c` | `f5be9e89` |

G099에는 근거가 참조한 회귀 소스도 포함했다. A050 포트는 버전·주 셀 주소·문단·원문을 검사한다. G088 포트는 원본과 명시 승인을 다시 검사한다. A050 신규 UI·Agent 및 G088 레시피 소비자 메뉴는 후속 범위다. 기존 바탕쪽 위치 메뉴는 유지했다.

G059는 합성 문서의 본문 쪽 삭제·재열기를 조사하는 래퍼 시험이다. 같은 구역의 여러 쪽이 같은 토큰을 받으며 배경이 있어도 계획이 허용되는 관찰은 그대로다. 표적 페이지를 승인과 결합하는 보호나 제품 메뉴는 추가하지 않았다.

## Windows 표적 결과

**앱 27건, 래퍼 3건 통과, 실패 0건.** HWP·HWPX에서 주 셀 문단 지정 교체·Undo·재열기, 같은 중첩 셀 문단의 합성 게시 확인·잘라내기, 주소·선택·소유자가 바뀐 경우의 거절 및 원본 보존을 확인했다. 기존 본문·셀·PNG 자르기와 표 삭제·병합도 통과했다. 각주·미주·머리말, 누름틀·글상자의 소유자와 내용 변경 후 선택 복원 경계를 확인했다.

바탕쪽 위치 레시피 포트의 이전 위치·원문·구역·명시 승인, 단일 Undo와 양형식 사본을 검사했다. 기존 바탕쪽 메뉴 및 단색 배경·셀·빈 표 레시피도 실행했다. N045 합성 정책, 혼합 PDF/DOCX/XLSX, 기존 책갈피 출시·내부·합성 전송 승인도 통과했다.

기준에 있는 예약 글상자 보호로 동일 형식 재저장은 가능하고 손실이 발생하는 HWP→HWPX 변환은 `ContentLoss`로 거절됐다. 교차 형식에서 예약값을 보존해 변환하는 경로는 없다. G059의 쪽 토큰·배경 한계는 위와 같다.

일반 Windows 릴리스는 종료 0이었다. 최초 전체 Cargo에서 새로 지원되는 기록 스키마 8을 기존 미래 스키마 테스트가 미지원으로 단언해 종료 101이었다. `118581b4`에서 픽스처를 `LATEST_RECORDING_SCHEMA + 1`로 바꿨다. 수정 범위는 테스트이며 G088 기록 형식과 다른 제품 코드는 그대로다. 전체 재실행은 종료 0, **57개 타깃에서 433건 통과, 실패 0건, 기본 제외 28건**이었다.

| 로그 | SHA-256 |
| --- | --- |
| `release.log` | `8e9b1994f517add62177e42ab7542fc10c6b9b4e028c8a31b0388966e38485cb` |
| `cargo-recheck.log` | `388d98c8e54a7eef27bd928f37659d3d2364ab59aa5d3088597ddeb5c6b8cb2d` |
| `win32-status.log` | `22e2a9d4ac40ffc7917181a44cffe0828922e3830933d0a8c3d077a892a87372` |
| `wrapper.log` | `65bf47e74ed06c7d2d663e2ceadf4810bb6f2d694c2323491f189606cef32b59` |

## 재현

Windows GNU Rust 1.93.1과 LLVM-MinGW 및 준비 엔진 `51a97fdb577378f1`을 사용했다. 체크아웃의 패치 SHA-256 254개는 준비 매니페스트와 일치했다. 시험 출력은 `build/rhwp-wrap/integrate-0029`에 있다.

```powershell
$qa = 'build/rhwp-wrap/integrate-0029'
$env:JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD = '1'
foreach ($filter in Get-Content "$qa/filters.txt") {
    & "$qa/editor.exe" $filter --include-ignored --test-threads=1 --nocapture
}
& "$qa/wrapper.exe" full_body_page_deletion_engine_probe reserved_hwp_textbox_alignment_rejects_only_cross_format_save textbox_vertical_alignment_bits_survive_native_save --test-threads=1 --nocapture
$common = '--release','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/native-six/cargo-target'
cargo build @common --bins
cargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

격리 앱 바이너리는 `native-isolated-desktop-tests,model-loopback-tests`를 사용했다. 검사마다 새 프로세스·폐기 프로필과 비활성 데스크톱을 썼다. 혼합 자료 시험은 기존 로컬 Poppler의 절대 경로를 `JUEONY_PDFTOTEXT`에 지정했다. 실제 사용자 프로필·키·클립보드, 외부 공급자, 물리 입력·IME 및 독립 한컴 한글은 미실행이다.
