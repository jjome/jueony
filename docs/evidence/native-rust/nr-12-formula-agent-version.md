# NR-12 N010 수식 채우기와 AI 승인 버전

main `f34a0f3a` 기준으로 HWP와 HWPX에 각각 본문과 일반 표를 준비한다. 본문 교체 응답을 기존 AI 검토 경로로 승인한 후 표의 실제 수식 채우기 메뉴를 취소하고 다시 열어 적용한다. 취소는 버전을 유지한다. 수식 적용은 한 버전을 만들고 뒤늦게 적용된 AI 승인은 현재 문서를 바꾸지 못한다. 한 번의 Undo와 Redo로 수식 결과가 사라졌다 다시 나타나며, 재열기에서 본문과 수식 결과, 참조 셀을 확인한다. 두 입력 파일의 바이트도 비교한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 native_formula_fill_menu_opens_and_saves_both_formats native_agent_review_queue_integration nested_header_copy_rejects_focus_and_blocks_unsupported_formula_fill
```

캐시 실행 로그는 `build/rhwp-wrap/table-spans-cached/formula-agent-candidate-win32.log`에 있다. 이 후보는 기존 버전 검사의 양형식 회귀를 추가한다.
