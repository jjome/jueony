# NR-12 N010 수식 참조 채우기

`Jueony::fill_table_formulas(version, TableFormulaFill { … })`는 첫 대상에 대한 수식 템플릿을 받아 한 행 또는 열을 채운다. 상대 참조는 대상 위치에 맞게 이동하고 `$A1`, `A$1`, `$A$1`은 해당 축을 고정한다. 범위의 양 끝도 같은 규칙을 적용한다. 해석된 A1 표현식과 계산 결과는 rhwp의 저장 수식 필드에 넣는다. 달러 표시는 채우기 템플릿에서 해석된다. 지원 대상은 고정 엔진에서 계산식 필드 삽입을 지원하는 일반 한 문단 셀이다.

문서 버전을 확인하고 한 건의 Undo로 편집을 기록한다. 표 밖 참조나 대상 범위를 거절한다. 대상 가운데 늦게 실패하는 셀이 있으면 전체 범위를 원복한다. 표 안의 비대상 문단, 다른 구역과 리소스를 대조하고 값이 달라졌으면 전체 편집을 거절한다.

Windows GNU Rust 1.93.1의 준비 캐시로 실행했다. 편집기 표적 2건에서 두 형식 입력으로 행·열 및 혼합 참조, 재열기 결과, 단일 Undo/Redo, 범위 오류와 마지막 대상 실패의 바이트·Redo 보존을 확인했다. 래퍼 표적 1건은 두 형식 재열기 뒤 실제 수식 필드와 고유 ID, 저장된 표현식과 결과를 확인했다.

```powershell
cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/table-spans-qa --test table_formula_fill
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --test native_table_formula_fill
```

캐시 로그는 `build/rhwp-wrap/table-spans-cached/table-formula-field.log`, `native_table_formula_fill.log`, `all_formula_fill_tests.log`에 있다.

01번 Window·메뉴 통합 후보는 `TableFormulaFill`과 `Jueony::fill_table_formulas`를 사용한다. 이 포트는 `3aac9405`와 `ee150387` 위에 있는 `a067880e`의 공용 셀 검증을 사용한다. 실제 한글 앱 비교와 기존 수식 필드 자체를 템플릿으로 복제하는 경로는 후속 범위다.
