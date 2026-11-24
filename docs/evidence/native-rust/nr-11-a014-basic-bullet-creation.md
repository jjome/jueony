# NR-11 A014 새 기본 글머리표

기준은 `4da304fd`다. 편집 메뉴 **새 기본 글머리표**(`1592`)에서 아직 저장되지 않은 기본 문자 하나를 선택한다. 번호가 없는 일반 본문 한 문단에 새 글머리표 정의를 추가하고 적용한다. 새 ID는 기존 목록의 끝에 추가되고, 정의와 적용은 한 번의 Undo/Redo로 함께 이동한다. 기존 문자와 같은 새 정의, 목록이 있는 대상, 그림·체크·복합 글머리표 생성, 끊어진 새 ID 참조를 거절한다. 이미 저장된 안전한 문자는 기존 **문단 글머리표** 메뉴에서 적용할 수 있다.

`Jueony::new_basic_bullet_characters`는 가능한 문자를 조회하고, `Jueony::create_basic_bullet`은 대상 버전 확인 후 새 버전과 정의 ID를 반환한다. 고정 rhwp의 기본 문자 포트를 사용한다. HWP는 매핑 레코드 개수를 검증하고 HWPX는 헤더의 저장된 ID와 문자 매핑을 대조한다. 기존 번호 자원·이웃 스타일·구역 및 열린 파일과 선택이 바뀌지 않은 상태만 적용한다.

## 재현

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib bullet -- --nocapture
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_new_basic_bullet_round_trips native_character_bullet_popup_preserves native_basic_numbering_creates_one_definition native_formatting_dialogs_reject_stale_targets win32_menu_ids_match --nocapture --test-threads=1
```

최종 래퍼 3건과 Win32 5건이 모두 통과했다. 두 형식에서 중복 문자 거절, 기존 번호가 붙은 대상 보호, 선택 유지, 오래된 팝업 거절, 생성과 단일 Undo/Redo를 검증했다. HWP의 매핑 레코드 개수 및 HWPX 헤더 목록 개수와 ID별 문자를 저장 후 재열어 대조했다. 기존 번호 정의 수와 이웃 번호·스타일, 입력 파일 바이트를 확인했다. 고정 엔진 소스 ID `51a97fdb577378f1`과 패치 254개 해시를 검증했다.

로그는 `build/rhwp-wrap/basic-bullet-wrapper.log`와 `build/rhwp-wrap/basic-bullet-win32.log`에 있다. 네이티브 Agent 공개 명령과 외부 한컴 앱 비교는 별도 범위다.
