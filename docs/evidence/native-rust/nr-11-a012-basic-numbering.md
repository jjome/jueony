# NR-11 A012 새 기본 문단 번호

기준은 `b4ba077f8a8c8cc972aacb235f458e94b5df95c3`다. 편집 메뉴의 **새 기본 문단 번호** 명령은 `1595`다. 번호가 없는 일반 본문 한 문단에 기존 라이브러리의 기본 십진 번호를 새 정의로 추가하고 적용한다. 입력 `형식:수준:시작값`의 형식은 `1` (1.), `2` ((1)), `3` (1))이며 수준은 1–7, 시작값은 1–65535다. 예를 들어 `2:1:23`은 첫 수준에 (23)을 지정한다.

`Jueony::create_basic_numbering`은 현재 문서 버전과 대상 문단, 기본 패턴과 0부터 시작하는 수준을 받고 변경 버전 및 새 정의 ID를 돌려준다. 새 정의와 문단 적용은 한 편집 이력이다. 기존 사용자 번호나 개요가 있는 대상, 불완전한 DocInfo, 번호 정의 한도, 새 ID가 이미 끊어진 번호·개요 참조에 걸리는 문서는 거절한다. 구역 개요·기존 번호 자원·문단과 글자 스타일은 유지한다. Win32 모달은 중간에 바뀐 대상을 G120 보호로 거절한다.

## 재현

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib basic_numbering_creation -- --nocapture
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_basic_numbering_creates_one_definition native_paragraph_numbering_dialog native_paragraph_outline_uses_saved_section_definition native_character_bullet_popup_preserves win32_menu_ids_match --nocapture --test-threads=1
```

래퍼 1건과 Win32 5건을 통과했다. 두 형식의 재열기에서 시작값 23, 나머지 수준의 시작값 1, 십진 형식 코드 0, 새 ID와 기존 번호 정의를 확인했다. Win32 검사에서 역선택, 취소·잘못된 값·오래된 선택 거절, 한 번의 Undo/Redo로 정의와 문단 적용을 함께 복원하는 동작을 확인했다. 대상 및 이웃 스타일, 기존 번호와 입력 파일을 대조했다. 기존 번호·개요·글머리표 회귀도 통과했다. 고정 엔진 소스 ID는 `51a97fdb577378f1`이며 패치 254개의 매니페스트 해시를 확인했다.

로그는 `build/rhwp-wrap/basic-numbering-wrapper.log`와 `build/rhwp-wrap/basic-numbering-win32.log`에 있다. 네이티브 Agent 공개 계약의 신규 연결, 임의의 번호 언어·형식, 외부 한컴 앱 비교는 별도 범위다.
