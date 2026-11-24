# NR-13 · G063 본문과 PNG를 새 쪽으로 붙이기

기준 `224253fd`. 편집 메뉴의 **현재 본문 쪽 복사 (텍스트와 PNG)**(1627)와 **본문과 PNG를 문서 끝에 새 쪽으로 붙이기...**(1628)를 연결했다. 원본은 현재 표시된 내부 쪽에서 선택한 직접 PNG와 검증된 일반 본문 한 문단이다. 쪽 복사 상태는 기존 순수·굵기 텍스트, PNG 개체 단독 복사와 별개다.

같은 탭과 문서 리비전의 마지막 일반 문단 끝에서만 승인할 수 있다. 확인창에 원본 쪽 번호와 본문을 표시하며 기본값은 아니요다. 이후 원본 복사 상태, 대상 캐럿·쪽·리비전을 다시 대조한다. 기존 도메인 트랜잭션으로만 적용하며 그림의 내장 자원은 새로 생성된다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_page_text_menu_checks_tab_revision_cancel_and_undo -- --test-threads=1 --nocapture
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native win32_menu_ids_match
```

위 명령은 재현용이다. Windows GNU Rust 1.93.1과 공식 준비 엔진 `14adbbf83c779371`의 255개 패치를 대조하고 읽기 전용 오프라인 의존성을 사용했다. 산출물·폐기용 프로필·로그는 `build/g063-append-ui`에 둔다. 외부 한글과 전체 Cargo 회귀는 실행하지 않았다.

HWPX 원본은 PNG 삽입 전의 한 줄 높이와 기준선을 저장하는 경우가 있었다. 새 쪽에서 한 텍스트 런의 높이가 PNG 높이로 재계산되고 기준선이 그 줄 안에 있는 경우만 허용했다. 기존 쪽과 새 쪽의 나머지 투영값은 그대로 비교한다.

격리 HWND 통합 회귀 1건(3.18초)과 공유 메뉴 ID 회귀 1건 통과. 실제 WM_COMMAND로 다른 탭, 확인 중 편집에 따른 stale, 표·Caption 거절, 취소를 확인했다. HWP·HWPX에서 3→4쪽, 같은 형식 파일 재열기, 텍스트·PNG 바이트·앵커 및 한 번의 메뉴 Undo로 원래 바이트 복원을 확인했다. 실행 로그는 native_page_text_menu_checks_tab_revision_cancel_and_undo.log 및 win32_menu_ids_match.log다.
