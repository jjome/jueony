# NR-11 A013 기본 문단 번호 모양 복제

기준은 `3b8ae9065fc2561dfde0c72e4929750e8a1bcb35`다. 편집 메뉴 **기본 문단 번호 모양 복제**의 통합 ID는 `1598`이다. 표시되는 원본 ID와 적용 수준 1–7을 `ID:수준`으로 입력하면 기본 십진 모양을 새 독립 정의에 복제해 목록이 없는 한 본문 문단에 적용한다. 원본의 시작값, 형식, 언어 코드, 문단 참조와 다른 정의를 보존한다. 정의 추가와 적용은 Undo 한 건이다.

`Jueony::cloneable_basic_numberings`는 고정 rhwp의 정규 레코드 검사와 A012의 7수준 기본 십진 형식 제약을 모두 만족하는 ID를 돌려준다. `Jueony::clone_basic_numbering`은 현재 문서 버전, 대상, 원본 ID와 0부터 시작하는 적용 수준을 받는다. 복합 번호 형식, 무효 ID나 수준, 지원하지 않는 새 ID, 다른 목록이 있는 대상, 오래된 버전이나 Win32 선택을 거절한다.

## 재현

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib basic_numbering -- --nocapture
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_basic_numbering_clone_keeps_source native_basic_numbering_creates_one_definition native_paragraph_outline_uses_saved_section_definition native_formatting_dialogs_reject_stale_targets win32_menu_ids_match --nocapture --test-threads=1
```

래퍼 2건과 Win32 5건을 통과했다. HWP와 HWPX에서 취소, 무효·복합 원본, 오래된 버전과 선택 거절, 역선택 유지, 저장 후 재열기와 단일 Undo/Redo를 확인했다. 래퍼는 재열기한 원본 정의 전체와 복제본의 저장값을 대조했다. Win32는 이웃 문단의 원본 번호와 양쪽 스타일, 입력 파일을 대조했다. 고정 엔진 소스 ID는 `51a97fdb577378f1`이며 패치 254개의 해시를 확인했다.

로그는 `build/rhwp-wrap/numbering-clone-wrapper.log`와 `build/rhwp-wrap/numbering-clone-win32.log`에 있다. 네이티브 Agent 공개 계약과 외부 한컴 앱 비교는 별도 범위다.
