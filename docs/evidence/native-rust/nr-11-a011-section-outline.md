# NR-11 A011 저장된 구역 개요 수준

기준은 `7c1d2ea0f74df2ef856c329bccf68a1fe190ee7f`다. 편집 메뉴의 **문단 개요 수준** 명령은 `1594`다. 선택이 속한 한 일반 본문 문단에서 현재 구역이 참조하는 저장 개요 정의의 지원 수준을 표시한다. 입력 `1–7`은 해당 수준을 적용하고 `0`은 해제한다. 같은 수준이나 이미 해제된 상태에 같은 값을 제출해도 이력을 추가하지 않는다. 팝업 적용은 기존 G120 대상 검사를 사용한다.

앱의 `Jueony::paragraph_outline`과 `Jueony::set_paragraph_outline`은 각각 정의 ID·현재 수준·수준 지원 여부 조회와 버전 검증 편집을 제공한다. 앱 포트의 수준은 0부터 시작하며 `None`은 해제다. 구역 참조를 따르는 일반 본문만 사용한다. 기존 문단 번호와 글머리표, 문단 자체의 개요 정의 참조, 없는 구역 정의, 확장 수준 또는 저장 형식이 빈 수준은 거절한다. 스타일 ID, 문단의 다른 모양, 글자 모양과 구역·공유 목록 정의를 보존한다. 기존 고정 rhwp 개요 포트와 래퍼의 보존 검사를 사용한다.

## 재현

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib section_outline_level -- --nocapture
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_paragraph_outline_uses_saved_section_definition native_paragraph_numbering_dialog native_character_bullet_popup_preserves body_style_menu_applies win32_menu_ids_match --nocapture --test-threads=1
```

고정 엔진 소스 ID `51a97fdb577378f1`와 패치 254개의 매니페스트 해시를 확인했다. HWP와 HWPX에서 역선택, 취소·잘못된 수준·오래된 선택과 버전 거절, 같은 수준 재적용, 수준 2 적용·해제와 Undo/Redo를 확인한다. 파일을 다시 열어 구역 정의 ID, 스타일 ID, 가운데 정렬, 이웃 문단의 사용자 번호와 입력 파일 바이트를 대조한다. 래퍼는 구역 정의 없는 문단과 기존 목록 문단의 거절도 검사한다.

최종 래퍼 1건과 Win32 5건이 통과했다. 번호·글머리표·문단 스타일 회귀와 메뉴 ID 검사를 포함한다. 로그는 `build/rhwp-wrap/paragraph-outline-wrapper.log`와 `build/rhwp-wrap/paragraph-outline-win32.log`에 있다. 현재 네이티브 Agent 공개 계약에는 이 명령이 연결되어 있지 않다. 외부 한컴 앱 비교는 미실행이다.
