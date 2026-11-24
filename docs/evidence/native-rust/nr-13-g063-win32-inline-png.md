# NR-13 · G063 Win32 인라인 PNG 복사와 붙여넣기

기준 `75bf17b0`. 편집 메뉴의 **선택한 본문 PNG 복사 (앱 전용)**(1625)와 **본문 PNG 붙여넣기 (앱 전용)...**(1626)로 접근한다. 그림 복사 상태는 순수 텍스트·굵기 복사와 별개이며 시스템 클립보드에는 접근하지 않는다. 원본은 표시 쪽에서 직접 선택한 단일 인라인 PNG다. 상태에는 탭, 문서 리비전, 실제 쪽, 원본 개체 주소가 들어간다.

붙여넣기 대상은 같은 탭·문서·리비전의 다른 일반 본문 문단이다. 확인창 기본값은 아니요이며, 승인 후 탭과 대상 캐럿 및 원본 소유권을 다시 확인한다. 복제는 기존 도메인 포트의 원자 삽입으로 새 내장 자원을 생성한다. 같은 PNG가 별도 자원으로 저장될 수 있다. 쪽 본문 전체 복제, 다른 문서, Caption과 복합 개체는 지원 범위 밖이다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_page_text_menu_checks_tab_revision_cancel_and_undo -- --test-threads=1 --nocapture
```

위 명령은 재현용이다. Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`의 패치 254개 및 오프라인 캐시로 빌드했다. 무시된 `build/g063-ui`에 프로필과 로그를 뒀다. 전체 Cargo와 외부 한글 앱 검증은 실행하지 않았다.

최종 window-verified.exe에서 양형식 통합 메뉴 검사가 1건(11.01초), 메뉴 ID 검사가 1건 통과했다. 캡션·다중 그림 선택, 선택 없는 복사, 다른 탭, 잘못된 쪽 소유 및 취소를 검사했다. 정상 승인 뒤 동일 형식 재열기에서 원본과 복제본의 존재, 복제 PNG 바이트·크기·새 앵커를 확인하고 메뉴 Undo 한 번으로 편집 전 바이트를 복원했다. 로그는 verified-native_page_text_menu_checks_tab_revision_cancel_and_undo.log와 verified-win32_menu_ids_match.log다.
