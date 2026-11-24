# NR-12 N010 중첩 제목행이 있는 표의 수식 채우기

main `6f4eed9a`를 포함한 로컬 병합 `028bb6bb` 기준이다. HWP와 HWPX로 인코딩한 `split-nested-heading.hwpx`에서 둘째 쪽의 B11과 B12를 고정 엔진에 각각 넘겼다. `=A11+A11`와 `=A12+A11` 모두 `InvalidField("복합 셀의 역참조를 확인할 수 없습니다.")`로 거절됐다.

고정 엔진의 `affected_formula_cells`는 수식을 확정하기 전에 같은 표 전체를 검사한다. 대상 범위 밖의 제목 셀도 역참조 검사에 포함되며 이 픽스처에서는 제목 셀의 중첩 표 때문에 실패한다. 래퍼는 같은 표의 셀에 중첩 표가 있으면 미리보기와 적용을 모두 `Unsupported`로 거절한다. 메뉴 미리보기에는 표 구조가 지원 범위 밖임을 표시한다.

두 형식에서 원본 중첩 제목 셀 클릭과 Win32 F5, 반복 쪽 대응 좌표의 거절, B11:B12 미리보기 및 직접 적용 거절을 검사한다. 거절 뒤 버전과 Undo/Redo가 유지되고 원본 파일 바이트 및 별도 저장 기준 바이트가 일치하는지 확인한다. 재열기에서 제목과 중첩 표가 보존되고 계산 결과가 생기지 않았는지 검사한다. 일반 표의 실제 수식 메뉴는 양형식에서 취소·적용, Undo/Redo 및 저장·재열기를 독립적으로 검사한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 nested_header_copy_rejects_focus_and_blocks_unsupported_formula_fill native_formula_fill_menu_opens_and_saves_both_formats
```

로컬 캐시 경로는 `build/rhwp-wrap/table-spans-cached`다. 고정 엔진 직접 호출은 `probe-formula-scope.log`, 격리 Win32 표적 시험은 `nested-formula-scope-win32.log`, 정수·날짜·메뉴 ID 회귀 5건은 `win32_nested_formula_scope.log`에 기록했다.
