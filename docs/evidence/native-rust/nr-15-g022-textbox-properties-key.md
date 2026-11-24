# NR-15 G022 선택 글상자 속성 키

기준 `5f6299c328b4a347d81962e79bc8bc2669e50e1b`에서 수정 키 없는 `P`를 기존 **글상자 마지막 문단 편집**에 연결했다. 본문 직속의 지원되는 글상자가 현재 버전과 쪽에서 편집 가능한 상태이며, 그림·수식 선택이 동시에 유효하지 않을 때만 연다. 기존 적용 단계가 탭·버전·소유자·원문을 다시 검증한다. 창 포커스, TSF 조합, 본문 범위와 반복 입력에는 기존 키 보호 조건을 적용한다.

격리 Win32에서 HWP/HWPX의 직속 글상자를 실제 창 좌표로 선택했다. 취소 뒤 선택, 포커스, 캐럿, 원문과 버전이 유지됐으며 Undo 항목이 생기지 않았다. 키로 다시 열어 한글과 보조 평면 문자를 포함한 편집을 승인했다. 같은 형식으로 저장·재열기한 뒤 정확한 소유자의 글상자만 편집됐고 본문과 표 캡션이 보존됐다. 한 번의 Undo로 기준 인코딩이 복원됐으며 입력 파일 바이트가 유지됐다.

표와 미선택 상태에서 단축키가 처리되지 않았고, 본문의 일반 `p` 입력과 Undo를 확인했다. 활성 TSF 조합 중에는 단축키가 처리되지 않았고 반복 키에는 모달이 열리지 않았다. 합성 `grouped-textbox.hwpx`에는 ‘그룹 표시’ 텍스트를 담은 글상자와 사각형을 묶어 두었다. 양형식에서 해당 텍스트의 실제 쪽 좌표를 클릭해도 지원 가능한 글상자가 선택되지 않았고 `P`가 모달을 열지 않았다. 원본·버전·Undo 상태가 유지됐다. PNG 크기·배치와 읽기 전용 수식 정보 회귀도 통과했다.

## 재현과 결과

Windows GNU Rust 1.93.1과 검증된 고정 엔진 `51a97fdb577378f1`의 캐시로 현재 래퍼·편집기·테스트 하니스를 빌드했다. 격리 데스크톱 생성 권한으로 다음을 실행했다.

```powershell
& 'build/rhwp-wrap/nr15-textbox-5f/harness.exe' --include-ignored --test-threads=1 --nocapture native_selected_textbox_modal native_equation_inspector native_selected_png_resize_modal native_selected_png_placement_modal pdf_export_requires_both_shortcut_modifiers win32_menu_ids_match_only_genuine_menu_commands
git diff --check
```

같은 표적을 Cargo에서 빌드하려면 검증된 준비 엔진과 오프라인 캐시를 사용해 `cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr15-textbox-5f/cargo-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native`를 실행한다. 위 하니스 명령의 옵션과 필터는 Cargo의 `--` 뒤에 넣는다.

6건 통과 · 0건 실패. 로그는 `build/rhwp-wrap/nr15-textbox-5f/win32.log`이며 SHA-256은 `205bb406c9c313d2344a77962958a31cae1dc47189e39a5ef916d81ca4051d01`이다. 물리 한국어 IME와 전체 릴리스는 이번 후보에서 실행하지 않았다.
