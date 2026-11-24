# NR-14 Win32 각주 탐색과 문서 탭 Session 검증

기준은 `4c376492`이다. 기존 각주 탐색 후보 `6755e04c`를 병합한 `b153e35c43e4ad28267655b0400d3a3d4e475a45`에서 검증했다. 기준 대비 앱 소스 변경은 각주 탐색 메뉴와 이동 경로이며, Session 구현은 기준 커밋에 포함되어 있다.

7개 표적 검사가 통과했다.

- HWP·HWPX에서 각주 다음·이전 메뉴, 페이지 간 본문 캐럿 이동, 문서 경계, 편집기 포커스, 원본·리비전·Undo 보존을 확인했다. 기존 미주 이동도 같은 두 형식에서 통과했다.
- HWP·HWPX에서 실제 Win32 각주 편집 모달의 소유자, 입력·취소 후 편집기 포커스와 본문 캐럿 반환을 확인했다.
- 기존 점 메모 찾기·이전/다음, 수정·삭제, Undo 및 HWP·HWPX 저장 후 재열기를 확인했다.
- 같은 후보에서 Win32 문서 탭의 상태 격리, 탭 투영 거부 시 Session과 문서 상태 보존, 메뉴 ID 검사를 통과했다. 각주 이동 도중 탭을 전환하는 교차 시나리오와 외부 한글 앱, 물리 키보드·IME는 `NOT_RUN`이다.

## 재현

고정 엔진과 Windows GNU Rust 1.93.1을 사용했다. 필터별 로그는 `build/rhwp-wrap/ad0-memo-navigation/4c-session-*.log`에 있다.

```powershell
$filters = @(
    'native_footnote_navigation_moves_body_caret_across_pages_in_both_formats'
    'native_body_footnote_modal_restores_owner_and_caret_in_both_formats'
    'native_endnote_navigation_moves_body_caret_across_pages_in_both_formats'
    'native_point_memo_search_and_navigation_preserve_both_formats'
    'native_document_tabs_isolate_document_state'
    'rejected_tab_projection_leaves_the_session_and_documents_unchanged'
    'win32_menu_ids_match_only_genuine_menu_commands'
)
$out = 'build/rhwp-wrap/ad0-memo-navigation'
foreach ($filter in $filters) {
    cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir "$out/target" --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```
