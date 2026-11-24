# NR-17 N001 겹침 표 캡션의 Win32 다른 이름 저장

기준은 `da29ebae50ec7ddad0570fc8acc57e8ef3292d81`이다. Windows GNU Rust 1.93.1, 준비 엔진 `14adbbf83c779371`과 패치 255개를 사용했다. 이 기준에는 메뉴 ID 보정이 포함돼 있다. 앱의 기존 격리 Win32 하니스와 `IFileSaveDialog` 승인·취소 자동화를 재사용한다.

코퍼스는 `804fc034e82b5cd906a8c90832aefe04329ae9b8`의 `docs/evidence/native-rust/nr-17-n001-caption-placement-save-as.md`에 있는 래퍼 명령으로 생성한다. 그 검사는 위·아래·오른쪽 캡션을 두 형식에서 다룬다. 이번 Shell 시험은 그중 표 아래 캡션을 선택한다. 원본과 사본 경로는 폐기용 임시 디렉터리에서 생성한다. 원래 문서를 편집한 뒤 취소 시에는 출력이 없고, 연결 원본의 파일 ID·바이트와 dirty 개정이 유지돼야 한다. 승인 시에는 HWP와 HWPX 사본을 같은 형식으로 재열고 표의 위치, 후속 본문의 UTF-16 시작과 캐럿 Y, 캡션의 표 소유자 및 내용을 비교한다. 원시 캡션 좌표는 래퍼에서 확인한 저장 바이트의 SHA-256과 연결한다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:N001_MATRIX_DIR = (Resolve-Path build/n001/matrix).Path
$env:TEMP = (Resolve-Path build/n001/profiles).Path
$env:TMP = $env:TEMP
$c = @('test','--offline','--locked','--jobs','1','--target','x86_64-pc-windows-gnu','--target-dir','build/n001/target','--manifest-path','apps/editor-native/Cargo.toml')
$env:JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD = '1'
cargo @c --features native-isolated-desktop-tests --bin jueony-editor-native n001_captioned_overlap_shell_save_both_formats -- --ignored --nocapture
Remove-Item Env:JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD
cargo @c --features native-isolated-desktop-tests --bin jueony-editor-native g105_captioned_overlap_shell_save -- --nocapture
cargo @c --test native_multipage_storage page_crossing_overlap_with_metadata_loss -- --nocapture
```

`JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD`는 명시적으로 선택한 검사 프로세스에서 기존 격리 데스크톱 경로를 사용하게 한다. 한글 2024와 실제 사용자 문서는 범위 밖이다.

## 결과

- `build/n001/shell-da29-final.log`의 실제 Shell 표적 1건이 두 형식 모두 통과했다. 표 Y는 HWP 247.33 DIP, HWPX 255.33 DIP였다. 앱 캐럿의 줄 전환 인덱스 `[0, 54, 107, 161, 214, 267, 321]`는 취소·승인·재열기 흐름에서 유지됐다. 사본 SHA-256은 각각 `4cbbf05b59f363fdd39671c1bdbc6ffb3dd78bd435abebdc32406c5f52e5109e`, `d5ddd59242e2e8e507dafe374449281fbb80d04ea601f06235f31a4f02f42357`로 원시 렌더를 검사한 래퍼 출력과 일치했다.
- 초기 검사에서 래퍼의 렌더 줄 시작 `[0, 53, 106, 160, 213, 266, 320]`을 앱 캐럿 인덱스에 그대로 대입해 실패했다. 두 값은 각 계층에서 저장 전후를 비교했다. HWPX는 별도의 Undo 후 일반 저장에서 사본의 ZIP 바이트가 다시 직렬화됐다. Undo 뒤 재열기에서 두 형식의 본문과 배치가 복원됐고 두 원본의 파일 ID와 바이트는 그대로였다. 기존 G105 양·음 HWP 회귀도 통과했다. 로그는 `build/n001/shell-da29-g105.log`다.
- `build/n001/shell-da29-protection.log`의 파일 포트 표적도 통과했다. 페이지 경계 겹침 변환은 빈 신규 대상에서 `ContentLoss`, 기존 대상에서 `TargetExists`를 반환했으며 두 파일의 SHA-256이 유지됐다. 제품 소스 변경은 없었다.

## 위·오른쪽 캡션 확장

기준은 `19c809bdc76e0396182d10ac86b4c2ee29db8c09`이다. 동일한 준비 엔진 `14adbbf83c779371`의 매니페스트에서 패치 255개의 해시를 확인했다. 같은 하니스에서 위·아래·오른쪽 캡션과 HWP·HWPX의 여섯 조합을 검사한다. 위·오른쪽의 기대 표 Y와 사본 SHA-256은 기존 원시 렌더 검사 결과에서 가져왔다. 시험마다 실제 Shell 취소·승인과 경로 재열기를 수행하며, 원본 파일 ID 및 바이트와 캐럿 줄 시작·좌표·표 및 캡션 소유를 비교한다.

이 기준에는 코퍼스 생성 래퍼가 포함되어 있다. 위의 앱 검사 전에 `N001_MATRIX_DIR`을 빈 디렉터리로 준비하고 다음 명령을 실행한다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --target-dir build/n001/target --manifest-path engine/rhwp-wrap/Cargo.toml --test overlap_tail_storage n001_caption_direction_matrix -- --nocapture
```

Windows GNU 오프라인 표적 3건이 통과했다. `build/n001/matrix-19c809bd.log`는 여섯 조합의 렌더 줄 시작과 표·캡션 좌표 및 사본 해시를 기록한다. `build/n001/shell-19c809bd.log`는 동일한 여섯 조합의 실제 취소·승인·재열기 및 Undo를 기록한다. 모든 사본 SHA-256이 래퍼와 일치했고, 각 원본 파일 ID와 바이트가 유지됐다. `build/n001/protection-19c809bd.log`는 페이지 경계 겹침 HWPX→HWP에서 `ContentLoss`와 출력 미생성, `TargetExists`와 기존 대상·원본 해시 보존을 확인했다. 수정 범위는 테스트와 근거 문서다. 한글 2024는 실행하지 않았다.
