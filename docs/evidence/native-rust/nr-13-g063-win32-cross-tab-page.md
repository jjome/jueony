# NR-13 · G063 같은 업무의 열린 탭 사이 PNG 본문 쪽 붙이기

기준 `dd2b6e79`. 기존 편집 메뉴의 PNG 본문 쪽 붙이기(1628)를 사용한다. 같은 탭이면 기존 승인 경로를 사용한다. 다른 열린 탭이면 탭에 기록된 문서와 업무, 현재 업무, 원본 캡처 업무를 확인하고 원본·대상 탭 이름을 확인창에 표시한다. 업무 미설정 탭은 동일 창에서 업무 미설정 상태일 때만 허용한다. 새 탭·파일 열기에서 문서 신원을 기록하므로 해당 경로의 파일 교체는 앞 문서의 범위를 재사용하지 않는다.

탭마다 앱 호스트가 별개여서 승인에 양쪽 호스트 신원과 문서 리비전을 묶는다. 주차된 원본은 읽기 전용으로 검증하며 대상 호스트에서만 기존 동일 형식·용지·기본 서식 포트를 적용한다. 승인 후 원본과 대상 탭, 업무, 문서 리비전, 대상 마지막 캐럿을 다시 대조한다. 교차 형식과 다른 업무는 지원하지 않는다.

```powershell
cargo test --locked --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_page_text_menu_checks_tab_revision_cancel_and_undo -- --test-threads=1 --nocapture
```

위 명령은 재현용이다. Windows GNU Rust 1.93.1과 검증된 255패치 엔진 `14adbbf83c779371`의 동일 기능 플래그 캐시를 사용한다. 산출물과 폐기용 프로필 및 로그는 `build/g063-cross-tab`에 둔다. 전체 Cargo 및 일반 릴리스는 시작하지 않았다.

격리 HWND 통합 검사 1건(2.97초), 공유 메뉴 ID 검사 1건 통과. 동일 탭 기존 경로와 HWP·HWPX의 다른 탭 경로를 실제 WM_COMMAND에서 확인했다. 대상 업무 불일치는 합성 탭의 업무 값을 바꿔 시험했다. 다른 형식, 취소, 승인 중 대상 리비전 변경을 거절했고, 승인한 두 형식에서 새 파일 재열기·원본 파일 바이트·한 Undo를 확인했다. 업무 전환 대화상자 자체와 원본 탭의 편집을 확인창 중 강제로 발생시키는 검사는 실행하지 않았다. 실행 로그는 build/g063-cross-tab/native_page_text_menu_checks_tab_revision_cancel_and_undo.log 및 win32_menu_ids_match.log다.
