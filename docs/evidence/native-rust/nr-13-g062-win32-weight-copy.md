# NR-13 · G062 Win32 쪽 본문 굵기 유지

기준 `5555b857`. 편집 메뉴에서 기존 **현재 쪽 본문 텍스트 복사 (앱 전용)**로 캡처한 뒤 **쪽 본문 붙여넣기 (앱 전용, 굵기 유지)...**(1624)를 명시적으로 선택한다. 기존 **쪽 본문 텍스트 붙여넣기 (앱 전용)...**는 순수 텍스트 경로를 그대로 사용한다. Windows 클립보드와 Ctrl+C/V를 사용하지 않는다.

굵기 유지 옵션은 캡처된 내부 한 쪽의 문단 전체 UTF-8 범위를 기존 G062 포트에 전달한다. 같은 창의 같은 탭·문서·리비전에서 표시한 쪽의 다른 일반 문단에 선택 없이 캐럿을 놓아야 한다. 확인창 기본값은 아니요다. 승인 뒤 캡처, 리비전, 표시 쪽과 대상 캐럿을 다시 확인한다. 도메인 포트가 대상·원본 문단 참조 또는 글꼴·굵기 외 속성을 검증할 수 없으면 안내 후 종료한다. 이 경로는 순수 텍스트 붙여넣기로 자동 전환하지 않는다.

HWP·HWPX 합성 파일의 보통·굵게·보통 경계를 같은 형식으로 저장하고 다시 열어 확인한다. 취소, 확인창이 열린 동안의 편집으로 인한 stale 승인, 기울임이 포함된 지원 외 원본은 변경을 적용하지 않아야 한다. 정상 삽입의 리비전은 한 건이고, 메뉴 Undo 한 번으로 편집 전 바이트를 복원한다. 원본 파일과 원본 쪽 및 앞쪽의 조판을 대조한다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_page_text_menu_checks_tab_revision_cancel_and_undo -- --test-threads=1 --nocapture
```

Windows GNU Rust 1.93.1에서 준비 엔진 `51a97fdb577378f1`의 패치 254개를 대조하고 읽기 전용 오프라인 캐시를 링크했다. 위 Cargo 명령은 재현용이다. 실제 실행은 `rustc`로 생성한 `build/g062-ui/window-tests.exe`를 사용한다. 임시 파일과 프로필은 무시된 출력 경로에 둔다. 문단 전체보다 좁은 범위 선택은 도메인 포트를 사용하며 이 메뉴에는 연결하지 않았다. 다른 문서 간 서식 복제, 넓은 서식 편집, HWP 가져오기는 범위 밖이다.

격리 Win32 데스크톱의 최종 바이너리에서 기존 순수 텍스트와 새 굵기 유지 옵션을 함께 실행한 `native_page_text_menu_checks_tab_revision_cancel_and_undo` 1건(5.65초), `win32_menu_ids_match_only_genuine_menu_commands` 1건이 통과했다. 두 HWP/HWPX 저장본의 굵기 경계, 대상 문단, 3쪽과 원본 쪽 조판을 확인했다. 로그는 각각 `native_page_text_menu_checks_tab_revision_cancel_and_undo.log`, `win32_menu_ids_match.log`다. 전체 Cargo 회귀와 독립 한글 앱 검증은 실행하지 않았다.
