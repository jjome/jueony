# NR-12 G095 표 속성의 저장 정밀도

기준은 `4da304fd`다. 네이티브 표 크기·셀 안 여백 메뉴의 기존 구현을 검증했다. `1 HWPUNIT = 127/36` 밀리미터의 천분의 일이다. 표시와 입력이 밀리미터 소수 셋째 자리까지 처리되므로 값 사이 간격이 표시 단위보다 크다. 지원 범위에서는 화면 아래로 사라지는 HWPUNIT가 없으며, 초기 표시를 읽고 입력에 남겨 두면 정확한 원래 정수로 환산된다. 제품 메뉴나 변환 코드는 변경하지 않았다.

- HWP·HWPX의 선택 셀을 너비 `11338`, 높이 `2552` HWPUNIT으로 만들어 각각 `39.998` mm, `9.003` mm가 표시되는지 확인한다. 취소 및 같은 값 확인은 리비전·dirty·Undo와 재직렬화 바이트를 유지한다.
- 너비만 40 mm로 바꾸면 `11339` HWPUNIT으로 1 증가하고 높이 `2552`는 유지된다. 높이만 9 mm로 바꾸면 `2551`로 1 감소하고 너비 `11338`이 남는다. 각 경우 별도 입력 사본에서 단일 Undo/Redo를 실행하고 실제 HWP·HWPX 저장 후 모든 셀의 크기와 텍스트, 최초 입력 바이트를 검사한다.
- HWPX 셀 안 여백을 편집해도 표 기본값 `[141, 143, 145, 147]` HWPUNIT를 유지한다. 저장된 개별 여백을 그대로 확인하면 동일 리비전과 저장 상태를 유지하며, 왼쪽만 `3.007` mm로 바꿔 다시 저장하면 나머지 세 값·표 기본값·이웃 셀 여백·본문을 보존한다. 기존 HWP 셀 여백 편집 거절도 검사한다.

## 재현

Windows GNU Rust 및 기존 준비 엔진 캐시를 사용해 `native-isolated-desktop-tests,model-loopback-tests` 바이너리를 만들었다. 실행에는 worktree 안의 폐기 프로필과 비활성 Win32 데스크톱을 사용한다.

```powershell
$qa = 'build/rhwp-wrap/g095'
& "$qa/editor.exe" native_table_cell_size_modal native_hwpx_table_size_axes native_hwpx_equal_columns native_hwpx_equal_rows native_hwpx_cell_padding native_table_default_padding three_millimetre_decimals win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
```

Cargo 재현 시 `cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g095/cargo --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests`에 `--`와 위 필터·인수를 붙인다.

**8건 통과, 실패 0건.** 기존 행·열 균등, 표 기본 여백 및 표시 단위 회귀도 통과했다. 준비 엔진 `51a97fdb577378f1`의 패치 SHA-256 254개가 매니페스트와 일치했다. 로그는 `build/rhwp-wrap/g095`의 `build.log`, `win32.log`, `prepared.log`다.

새 표 속성 UI, HWP 셀 여백 지원, Agent, 독립 한컴 한글, 물리 입력, 일반 릴리스 및 전체 Cargo는 이번 검증 범위 밖이다.
