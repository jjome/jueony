# NR-14 본문 각주 Win32 모달

기준 main은 `6f4eed9a`다. 기존 버전·소유자 기반 편집 포트 `551a4d63`과 서식 왕복 검사 `8609225c`를 각각 `2f5ebdc7`, `2f5b0129`로 재적용했다. 실제 Win32 모달 후보는 `4ab4ae4839c10eece8177fc0d831f567a8e7614d`다.

## 사용 및 검증 범위

본문 각주 표시 위치에 캐럿을 놓고 **캐럿 위치의 각주 편집** 메뉴를 실행한다. 고유하게 식별되는 각주의 첫 문단을 한 줄 편집 창으로 연다. 승인 시 현재 문서 버전, 정확한 각주 주소와 원문을 다시 검사하고 바뀐 UTF-8 구간만 편집 포트로 전달한다. 위치가 모호하거나 셀에 포커스가 있거나 본문이 선택된 상태에서는 편집을 적용하지 않는다. 미주, 후속 문단, 각주 삽입·삭제와 다음·이전 이동의 Win32 연결은 별도다.

격리된 실제 Win32 편집기에서 키 입력으로 본문 캐럿을 이동한 뒤 메뉴 메시지로 모달을 열었다. HWP·HWPX 각각에서 편집기 HWND가 모달 소유자이고 필드의 초기값이 첫 각주의 텍스트임을 확인했다. 취소 후 버전·원본 파일·캐럿을 대조했다. 적용 후 포커스와 캐럿이 본문 표시 위치로 돌아오고 문서 버전이 한 단계 증가하는지 확인했다. 저장·재열기에서 각주 주소와 순서, 인접 각주, 본문을 대조했다. Undo 한 번 후 저장·재열기에서 원래 각주 텍스트를 확인했다.

## 검사 명령

고정 엔진과 Windows GNU Rust 1.93.1 및 격리 데스크톱 권한이 있는 Windows에서 실행한다. 이번 검사는 캐시 의존성을 사용한 `rustc --test`로 수행했다.

```powershell
$runtime = '--offline','--locked','--manifest-path','apps/editor-native/Cargo.toml',
    '--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/6f4-footnote-validation'
foreach ($filter in 'native_body_footnote_modal_restores_owner_and_caret_in_both_formats',
                    'win32_menu_ids_match_only_genuine_menu_commands') {
    cargo test @runtime --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/6f4-footnote-wrapper-validation --lib 'rhwp::notes::tests' -- --nocapture --test-threads=1
```

Win32 필터와 래퍼 테스트가 각각 2건 통과했다. 래퍼 테스트는 양 형식에서 문자·문단 서식, 인접 각주, 체크포인트 복원과 이동한 각주 스타일 참조를 확인했다. 로그는 `build/rhwp-wrap/win32-ea16d34/6f4-footnote-*.log`에 있다. 준비 매니페스트 SHA-256은 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`다. 실제 한글 앱은 `NOT_RUN`이다. 기존 글상자 후보의 합성 Gemini 간헐 실패는 원인 미확인 상태이며 이 후보와 별도로 유지한다.
