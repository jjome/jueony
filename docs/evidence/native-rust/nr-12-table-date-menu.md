# NR-12 날짜 채우기 메뉴 후보

정수 채우기 `e5778bc8`과 main `64033d63`을 합친 첫 검증 SHA는 `8f24cff8a1cf0aeefc0351c6b32c22cb3e969405`다. 두 변경은 파일 충돌 없이 합쳐졌다. 이 기준에서는 정수 채우기의 F5 블록, 단일 Undo/Redo, 실제 HWP·HWPX 저장·재열기, 메뉴 ID를 Windows 표적 검사 3건으로 확인했다.

날짜 메뉴는 같은 F5 블록에서 첫 셀의 `YYYY-MM-DD`를 시드로 삼고 하루·한 달·한 해 단위를 제공한다. 정수와 날짜에 같은 미리보기·확인 경로를 사용한다. 확인 뒤 문서 버전, 쪽, 표, 시작·끝 주소를 재확인하고 같은 선택에만 적용한다. 메뉴는 일·월·년 각각 양의 한 단위 증가를 제공한다.

Windows 표적 검사 6건이 통과했다. 날짜 진행과 월말, 선택 변경 및 연도 범위 초과 거절, 한 번의 Undo/Redo, 실제 HWP 및 HWPX 파일 저장·재열기를 확인했다. 정수 메뉴 회귀, Win32 메뉴 ID, AI 승인 경로의 문서 버전·선택 내용 변경 거절도 같은 바이너리에서 확인했다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native -- integer_fill_menu_flow date_fill_menu_flow win32_menu_ids_match_only_genuine_menu_commands changed_active_document_revision_and_paragraph_digest_all_reject
```

Windows GNU Rust 1.93.1 캐시 빌드 스크립트와 로그는 `build/rhwp-wrap/table-spans-cached/VerifyIntegerFill64033.ps1`, `win32_integer_fill_64033.log`, `VerifyDateFill64033.ps1`, `win32_date_fill_64033.log`에 있다. 대화형 확인창과 한글 앱 비교는 화면 검증 범위다.
