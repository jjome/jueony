# NR-12 N010 템플릿 수식 채우기 메뉴

정수·날짜가 통합된 main `ea16d34`에 수동 계산 후보 `0d776ca2`를 합친 SHA는 `6ed015ad2501a7e0ca0c402713416b1d5c81fc7d`다. 같은 Win32 바이너리에서 기존 정수·날짜 모달 및 수동 계산 모달 2건, 메뉴·채우기 회귀 5건이 통과했다.

**편집 → 수식 채우기**는 F5로 선택한 한 행 또는 열의 셀 블록에 적용한다. 모달에 첫 대상의 수식 템플릿을 입력한다. 미리 보기는 전체 셀 수와 첫·마지막 대상의 해석된 수식을 보여 준다. 참조 조정은 저장 경로와 동일한 규칙을 사용한다. 모달은 수식이 바뀌면 다시 미리 보도록 하고, 적용 직전에는 문서 버전과 선택을 대조한다. 승인 시 기존 N010 경로가 해석된 수식 및 소수 2자리 결과를 저장 수식 필드로 기록한다.

최종 바이너리의 표적 검사 6건이 통과했다. 상대·절대 참조 미리보기, 범위 밖 참조와 선택 변경 거절, 단일 Undo/Redo, 실제 HWP·HWPX 저장 및 재열기, 주변 셀 보존을 확인했다. 래퍼의 수식 필드 검사 1건도 통과해 각 형식의 저장된 식과 결과를 확인했다. 최종 바이너리에서도 기존 정수·날짜 및 수동 계산의 실제 모달 검사 2건이 통과했다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- formula_fill_menu_flow win32_menu_ids_match_only_genuine_menu_commands
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 native_table_calculation_modal_round_trip native_table_fill_modals_cancel_and_apply_in_both_formats
```

캐시 재현 파일과 로그는 `build/rhwp-wrap/table-spans-cached/VerifyFormulaFillMenu.ps1`, `win32_formula_fill_ea16d34.log`, `table-formula-field.log`, `win32_calculation_ea16d34_desktop.log`, `win32_formula_fill_ea16d34_desktop.log`다. 수식 채우기 자체의 확인창 조작과 한글 앱 비교는 별도 화면 검증 범위다.
