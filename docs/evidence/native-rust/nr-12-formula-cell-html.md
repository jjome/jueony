# NR-12 N010 저장 수식과 셀 선택 HTML

main `837175fd` 기준으로 HWP와 HWPX에 수식 채우기 결과를 저장하고 재연다. 같은 표 주소의 C1과 C2에서 수식 필드 명령, 결과 텍스트와 필드 범위를 확인한다.

같은 두 셀 주소로 고정 엔진의 선택 영역 HTML 내보내기 함수를 호출한다. C1의 `=A1+A1`은 `6.0`, C2의 `=A2+A1`은 `7.0`으로 표시된다. 선택 HTML에는 표시 결과가 포함되고 저장 수식 문자열은 포함되지 않는다. 이 검증은 고정 엔진의 HTML 출력 경로를 호출한다.

```powershell
cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --test table_formula_fill -- both_serializations_store_the_resolved_references_as_formula_fields
```

캐시 Windows 실행 1건이 통과했다. 로그는 `build/rhwp-wrap/table-spans-cached/table-formula-html.log`다.
