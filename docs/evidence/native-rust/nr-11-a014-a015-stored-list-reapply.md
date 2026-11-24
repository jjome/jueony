# NR-11 A014/A015 저장 목록 재적용 검증

기준은 `f75684826eaa00dfdcd79533c37b07ccf6e3f16f`다. 이 기준의 편집 메뉴 **글머리표**(`1529`)는 일반 본문 한 문단에서 저장된 문자 글머리표를 선택하거나 해제한다. 이번 변경은 기존 구현에 검증을 보강한다. **문단 번호 설정**(`1524`)과 A012 새 번호 생성, A013 번호 모양 복제는 회귀 검사 대상으로 실행한다. 기준의 A013 통합 ID `1598`을 사용했다.

문자 글머리표 적용·해제는 한 문단의 캐럿 또는 선택 범위에서 실행한다. 두 문단 이상에 걸친 선택, 셀·중첩 셀, 다른 목록 종류, 지원하지 않는 그림·체크 글머리표, 끊어진 글자 모양 참조와 잘못된 ID는 지원하지 않는다. 팝업이 열린 동안 선택이 바뀌면 G120 검사가 적용을 거절한다.

A014의 새 글머리표 정의 생성에는 준비 엔진의 포트가 있다. 이 후보는 해당 포트를 네이티브 Rust 앱 명령에 연결하거나 실행하지 않았다. A014 `set_basic_bullet`과 A015 `set_paragraph_list`는 기존 브라우저 Agent 계약에 기록돼 있다. 이 후보의 네이티브 Agent와 외부 한컴 앱 비교는 미검증이다.

## 재현

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib bullet -- --nocapture
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_character_bullet_popup_preserves native_paragraph_numbering_dialog native_basic_numbering_creates_one_definition native_basic_numbering_clone_keeps_source native_formatting_dialogs_reject_stale_targets win32_menu_ids_match --nocapture --test-threads=1
```

래퍼 2건과 Win32 6건이 통과했다. HWP와 HWPX 각각의 실제 편집 메뉴에서 역선택과 취소, 두 문단 선택 및 오래된 팝업 거절, 적용·해제와 다시 적용, 두 번의 Undo와 두 번의 Redo를 확인했다. 각 상태를 저장해 재열고 문자 글머리표 카탈로그, 이웃 문단의 원본 번호·스타일·텍스트, 원본 파일 바이트를 대조했다. 래퍼 검사는 그림·체크 글머리표와 끊어진 글자 모양 참조가 선택 대상에서 빠지고 적용 요청에도 공유 자원이 유지되는지 검사한다.

로그는 `build/rhwp-wrap/list-reapply-wrapper.log`와 `build/rhwp-wrap/list-reapply-win32.log`에 있다.
