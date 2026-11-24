# G042 정식 준비 엔진과 G098 통합 회귀

격리 브랜치 `codex/nr15-g042-prepared-40319052`에서 기준 `40319052121b2f353310f3574070ea2eead16595`에 G042 후보 `e4bd097a2bc1e4e568b6ae9bf7b8471986a9c6d4`를 적용했다. 구현 커밋은 `38fbe92511bfe44757e13752475527ca1d02666a`다. 기존 G098 파일은 이 커밋에서 수정하지 않았다.

## 정식 준비

기존 로컬 rhwp 원본을 임시 디렉터리 접합으로 읽었다. HEAD는 `1a76570e833917d15817415a53c09ad61ab3203f`였으며 공식 스크립트의 원본 추적 파일 검사에서 변경을 찾지 못했다. 공식 스크립트는 전용 작업트리에 `git archive`로 대상 입력만 추출하고 패치마다 적용 전 검사, 적용, 즉시 역적용 검사를 순서대로 실행했다. 완료 뒤 읽기 접합을 제거했다.

```powershell
pwsh -NoProfile -File scripts/Build-DocumentEngine.ps1 -PrepareOnly
./scripts/Build-RhwpWrap.ps1 -Action Prepare -Component Editor -Offline
./scripts/Test-NativePreparedEngine.ps1 -PreparedEngine build/rhwp-wrap/pinned-rhwp -ReferenceEngine build/rhwp-engine/source-14adbbf83c779371
$patch = Get-ChildItem engine/patches -File -Filter '*g042-single-table-measurement.patch'
git apply --directory=build/rhwp-engine/source-14adbbf83c779371 --reverse --check -- $patch.FullName
```

준비 입력 ID는 `14adbbf83c779371`, 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`다. 정렬된 원시 패치 255개의 파일명·SHA-256이 매니페스트와 일치했다. 종전 254개는 같은 순서와 바이트였으며 마지막 G042 패치 SHA-256은 `f11c5c45847d3abb20d5906e85943ed9a3c2c0e894aed9c6e3c37aba274c4eb9`다. 최종 준비 트리의 G042 역적용 검사와 Cargo 입력 사본과의 2,117개 파일 SHA-256 대조를 통과했다.

## Windows 회귀

현재 브랜치의 래퍼와 에디터를 Rust 1.93.1 Windows GNU 오프라인 캐시로 다시 컴파일했다. 다음 하니스에는 앞서 동일한 254개 패치와 G042 오버레이로 빌드한 엔진 rlib를 사용했다. 당시 준비 소스에서 G042 패치를 별도로 재적용해 정식 준비 트리의 파일 2,117개와 SHA-256이 일치함을 확인했다.

```powershell
$o = 'build/rhwp-wrap/nr15-g042-prepared'
& "$o/wrapper-tests.exe" --test-threads=1 --nocapture table_rows::tests
& "$o/wrapper-tests.exe" --test-threads=1
& "$o/harness.exe" --include-ignored --test-threads=1 --nocapture native_g042_equalizes_verified_two_by_two native_hwpx_equal_rows native_hwpx_equal_columns native_table_cell_size_modal_guards
```

G098 표적 7건, 래퍼 전체 112건, 실제 격리 Win32 G042 4건이 통과했다. G098은 HWP/HWPX의 수직 병합 행 삭제, HWPX 삽입, 지원 외 표 거절, 초과 높이 원복을 확인했다. G042는 두 형식의 선택·균등·Undo/Redo·사본 재열기·원본 바이트와 두 합성 사본의 첫 페이지 PDF 생성을 확인했다. PDF 한글 글리프의 픽셀 동등성은 검사하지 않았다.

정식 매니페스트의 소스로 일반 Windows GNU `cargo build --release --locked --offline`을 완료했다. 새 릴리스의 `jueony-doc export-pdf`는 합성 HWP 첫 페이지를 새 파일로 저장했고 입력 SHA-256을 유지했다. Poppler `pdfinfo`는 A4 1쪽을 읽었다. `pdftoppm -f 1 -l 1 -r 72 -singlefile -png`에서 새 릴리스와 기존 릴리스 래스터의 SHA-256이 `0731d5f56730018ac8c7d8d8322374192e70c8bf95c4ddb2f0bedc7886508b48`로 같았다.

```powershell
$target = 'build/rhwp-wrap/nr15-0913/release-target'
cargo build --release --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target
& "$target/x86_64-pc-windows-gnu/release/jueony-doc.exe" export-pdf build/rhwp-wrap/nr15-g042-hwp-probe/input.hwp "$o/cargo-release-g042.pdf" 1
pdfinfo "$o/cargo-release-g042.pdf"
pdftoppm -f 1 -l 1 -r 72 -singlefile -png "$o/cargo-release-g042.pdf" "$o/cargo-release-g042-page"
```

같은 정식 준비 소스에서 에디터와 래퍼의 기본 Cargo 전체 스위트가 각각 종료 코드 0을 반환했다. 에디터는 통합 테스트 실행 대상 56개, 래퍼는 27개였으며 두 로그에서 실패 요약은 0건이었다. 기본 `#[ignore]` 경계는 유지했다. 별도의 Win32 G042 하니스만 지정한 네 테스트에 `--include-ignored`를 사용했다.

```powershell
cargo test --release --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target -- --test-threads=1
cargo test --release --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir $target -- --test-threads=1
```

로그와 하니스 재현 명령은 `build/rhwp-wrap/nr15-g042-prepared`에 있다.

| 로그 | SHA-256 |
| --- | --- |
| `manifest-test.log` | `547b33de9af37c882fc20ea677a71aa606021cbf80e8a8ee379c9a3fb4864707` |
| `patch-verification.log` | `c1e94ca77e257a20cfd97cde695d62973bb3cf816ac342a08e065df249673235` |
| `overlay-source-equivalence.log` | `fd5ab9c600ce220736402533dbc6172ad35a71eef96d979f30f1f8c8524e3fc6` |
| `focused-wrapper.log` | `f98cdef2e0d1007de92b9b7419174343563f583ae9e3b1b131f27a5e678dc6c4` |
| `full-cached-wrapper.log` | `cac8a1e1307f3504d122c32c05e3f416b3cd1f56a8207caf075cd9fd89778949` |
| `focused-editor.log` | `513a8e156e7074e8d7a78a43ee43ba1ca80790964a7e1f3a3af8948ba89c28f6` |
| `cargo-release.log` | `9c24b8ac9412207640e5131c9ed549222cc66eea317aab5084051cf2ad5e1ec8` |
| `cargo-release-pdf.log` | `d1d5b1513761cf80de181f33ef306a607a475b63999a2f100889185f432cb8a2` |
| `cargo-release-pdf-raster.log` | `f089d559229cc3fb0b838118c7af328cab13c33760b481c97a5aa33ff68ea53c` |
| `cargo-editor-tests.log` | `5bf2725028ce7e6b7e6d9ca460001c357f39e30dc308d3cce9a3e3eaef678ea4` |
| `cargo-wrapper-tests.log` | `25d3e5f2849904288f0b6add56b75b619ee9f97dcdd737e776027772ecbfdc60` |
