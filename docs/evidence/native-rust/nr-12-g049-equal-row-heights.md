# NR-12 G049 HWPX 행 높이 같게

기준은 `3b8ae906`이다. 한 쪽 HWPX 문서의 지원되는 일반 본문 표에서 F5로 연속한 두 행 이상과 표 전체 열을 선택한 다음 **선택한 행 높이 같게**를 실행한다. 명령 ID는 1597이다. 기존 열 균등의 범위 확인·정수 배분, 행 높이 편집의 엔진 명령, 셀 크기의 선택·탭·버전 검사를 재사용한다.

선택 행의 저장 높이 합을 유지한다. 나머지 HWPUNIT은 클릭 방향과 관계없이 위쪽 행부터 1씩 배분한다. 각 셀에 상하 유효 여백 이후 양의 내용 높이가 남아야 한다. 임시 변경 후 기존 고정 엔진의 표 내용 높이 측정으로 선택한 각 행에 내용이 들어가는지 확인한다. 표 공통 높이, 변경 밖 행·열, 셀 속성, 다른 본문·리소스와 한 쪽의 완전한 격자를 원자 편집 안에서 대조한다.

## 격리 Win32 결과

4행 2열 픽스처의 선택 행 높이 `[3200, 5000, 6802]`는 정방향과 역방향 모두 `[5001, 5001, 5000]`이 됐다. 두 열의 선택 높이 합은 `15002` HWPUNIT이다. 선택 밖 첫 행 `2900`, 두 열의 가로 치수·텍스트, 공통 높이 `20902` 및 행 합과의 차이 `3000` HWPUNIT을 확인했다. 선택 표시와 한 단계 Undo/Redo, HWPX 사본에서 렌더 및 저장 모델의 재열기, 입력 원본 바이트도 대조했다.

부분 열 선택 및 다른 탭의 이전 적용 대상을 거절했다. 별도 픽스처에서는 마지막 셀의 상하 여백이 각각 2300 HWPUNIT이었다. 배분 후 양의 내용 공간이 남아 첫 검사를 통과했으나 엔진에서 측정한 텍스트 포함 높이가 초과해 `InvalidRange`로 원복했다. Win32의 리비전·격자·Undo와 원본 파일, 편집 포트에서 원복 후 직렬화 바이트를 확인했다.

## 재현

준비 엔진 `51a97fdb577378f1`의 패치 SHA-256 254개가 일치했다. 로컬 Windows GNU Rust 캐시로 테스트 실행 파일을 만들고 worktree 내 폐기 프로필 및 비활성 Win32 데스크톱에서 실행했다.

```powershell
$qa = 'build/rhwp-wrap/g049'
& "$qa/editor.exe" native_hwpx_equal_rows native_hwpx_equal_columns native_hwpx_table_size_axes native_table_cell_size_modal native_table_default_padding native_hwpx_cell_padding win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
```

Cargo로 재현할 때는 `cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g049/cargo --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests` 뒤에 `--`와 위 필터·옵션을 붙인다.

격리 Win32 **7건 통과, 실패 0건**. `build/rhwp-wrap/g049`의 `prepared.log`, `build.log`, `relink.log`, `win32.log`에 실행 근거가 있다.

새 행 균등은 HWPX 전용이고 엔진의 한 쪽 내용 측정 계약을 따르므로 여러 쪽 문서·복합 표를 지원하지 않는다. HWP는 기존 크기 모달 회귀에서 확인했다. Agent, 독립 한컴 한글, 물리 입력, 전체 Cargo 및 일반 릴리스는 미실행이다.
