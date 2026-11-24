# NR-14 Win32 각주 탐색 합류

기준은 `57ebe781`이고 독립 합류 SHA는 `9cb22b442f0667bad53f0d2e528d493ce9766dd1`이다. 각주 탐색 기능 `12ab021a`와 [기존 증거](nr-14-win32-footnote-navigation-9671605d.md)를 충돌 없이 병합했다.

격리 Win32 6/6 통과했다. 각주·미주 메뉴를 HWP·HWPX에서 실행하여 요청한 주석 종류와 정확한 주소, 쪽 간 앞뒤 이동, 문서 경계, 편집기 포커스, 원본 바이트·리비전과 Undo 스택 보존을 확인했다. 각주 편집 모달, 메모 찾기부터 수정·삭제·Undo·재열기까지의 연속 경로, 구형 매크로 미리 보기·취소·승인·재열기와 메뉴 ID 회귀도 통과했다.

## 재현

```powershell
$filters = 'native_footnote_navigation_moves_body_caret_across_pages_in_both_formats',
    'native_endnote_navigation_moves_body_caret_across_pages_in_both_formats',
    'native_body_footnote_modal_restores_owner_and_caret_in_both_formats',
    'native_point_memo_search_and_navigation_preserve_both_formats',
    'native_macro_v1_preview_cancel_approve_and_reopen_both_formats',
    'win32_menu_ids_match_only_genuine_menu_commands'
foreach ($filter in $filters) {
    cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/ad0-memo-navigation/target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

준비된 고정 엔진과 Windows GNU Rust 1.93.1을 사용했다. 로그는 `build/rhwp-wrap/ad0-memo-navigation/57e-footnote-*.log`에 저장한다. 외부 한글 앱과 물리 키보드·IME는 `NOT_RUN`이다.
