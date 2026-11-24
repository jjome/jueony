# Windows 통합 검증 · 21edbc58

기준은 `21edbc58d8785e4ea9aae4b6298a59b197b1e799`다. 검증한 소스 트리는 `f96f04dc60421bc9bc93c6bd3fbb4c8cdb0784cc`다.

| 범위 | 입력 | 적용 |
| --- | --- | --- |
| G047 HWPX 열 너비 균등 | `bc4b08cb` | `33548c71`, `f96f04dc` |
| G100 빈 각주 및 소유 경계 | `aa4190e3`, `dc736031` | `55373861`, `53f22c06` |
| G022 기본 사각형 선택과 읽기 전용 P | `521fafdb` | `52971fc2` |
| A018 OpenAI 합성 책갈피 승인 | `00b10655` | `7b48c3eb` |

빈 각주의 전달 ref에는 근거 문서만 있었다. 그 문서가 가리키는 래퍼 구현과 Win32 시험을 함께 적용했다. 문단 기본 번호가 1595를 사용해 첫 통합 컴파일에서 E0081이 발생했다. 열 균등을 1596으로 옮겼으며 두 명령의 실제 메뉴 디스패치와 ID 목록을 각각 확인했다.

## 격리 Win32와 래퍼

- 격리 Win32 29건과 같은 바이너리의 번호·레시피 추가 회귀 4건이 통과했다. HWPX 열 균등의 합·나머지·저장과 기존 사각형 표 병합, 두 형식의 기본 도형 P·빈 각주·상속 머리말과 꼬리말·셀 레시피를 확인했다.
- 일반 텍스트 붙여넣기 실패는 본문과 셀의 역방향 선택·원본·Undo를 보존했다. 참고 자료 입력은 합성 HDROP을 사용했다. A018의 양형식 합성 책갈피 28가지, N045 합성 정책, 기존 본문 교체·삭제 도구 및 내부 책갈피 승인에서 허용과 거절을 확인했다.
- 래퍼 5건이 통과했다. 빈 각주 스타일·저장·체크포인트, 붙여넣기의 의도된 지연 실패에서 두 형식의 원복을 검사했다.

테스트마다 격리 데스크톱을 사용하고 테스트 실행기를 `--test-threads=1`로 실행했다. 전체 기능을 단일 사용자 문서의 연속 편집으로 결합하는 시험은 하지 않았다. Windows 시스템 클립보드와 물리 키보드·IME, 한컴 한글, 실계정 호출, 새 N045 설치는 미실행이다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW와 준비 엔진 `51a97fdb577378f1`을 사용했다. 패치 SHA-256 254개가 매니페스트와 일치했다. `build/rhwp-wrap/integrate-2049` 아래에 테스트 바이너리·로그와 폐기 프로필을 뒀다.

```powershell
$qa = 'build/rhwp-wrap/integrate-2049'
& "$qa/editor.exe" native_hwpx_equal_columns native_hwpx_rectangle_merge native_basic_rectangle basic_rectangle_stroke native_table_cell_size_modal native_table_default_padding native_hwpx_cell_padding nested_horizontal_span_menus window_footnote_test center_story_from_direct bold_story_from_direct direct_story_delete native_story_range_and_body_return native_cell_recording native_paste_rejection native_reverse_body_span_paste native_synthetic_pasted_reference_dispatch native_openai_bookmark_loopback_approval native_agent_point_bookmark_approval native_openai_rewrite_wire_integration native_openai_body_range_deletion native_institution_policy_guards_model_menu_dispatch win32_menu_ids_match --include-ignored --skip footnote_view_restart_probe --test-threads=1 --nocapture
& "$qa/editor.exe" native_basic_numbering native_hwpx_table_size_axes native_center_paragraph_recipe native_macro_v1 --include-ignored --test-threads=1 --nocapture
& "$qa/wrapper.exe" rhwp::notes::tests body_paste_rolls_back_late_validation_failure_in_both_save_formats --test-threads=1 --nocapture
```

실행 로그는 `win32.log`, `numbering.log`, `wrapper.log`다. 테스트 바이너리의 앱 기능 플래그는 `native-isolated-desktop-tests,model-loopback-tests`다.

## 정규 Windows Cargo

```powershell
$common = '--release','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/native-six/cargo-target'
cargo build @common --bins
cargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

두 명령 모두 종료 0이었다. 일반 릴리스는 편집기·문서 CLI·업무 CLI 바이너리를 생성했다. 기본 기능으로 실행한 전체 오프라인 Cargo는 **54개 타깃에서 414건 통과, 0건 실패, 27건 기본 제외**였다. 별도 격리 결과 33건은 이 집계에 합치지 않았다. 두 명령은 worktree의 오프라인 Cargo 홈을 사용한다.

| 로그 | SHA-256 |
| --- | --- |
| `release.log` | `3fdea85968a28e6a6a9f804e5ff60bfdb602b0333a6803f37b8f2e8197f26246` |
| `cargo.log` | `4765ceb90504a65697434b158f020aa62c6d21252f9d6100ed9fcb0ac245465c` |
| `win32.log` | `ff85a007461725a6c196b486b482ddd984e7fb606ae23d8c49eebb3aa5b0625d` |
| `numbering.log` | `753f740280534f95d2417fc51006a45b6bde166b10b9358229c13e957288971b` |
| `wrapper.log` | `bb8ffa331df54d6ea3f55ce356038a8b7484989c4d25e2d0c89d8f460448cd83` |
