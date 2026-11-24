# NR-14 G128 본문 점 메모 검색과 이동

기준 main은 `ad0da2bb`, 기능 SHA는 `107128821d29fcc6e886a1d59b696d6daf307db6`이다. **본문 메모 찾기**는 내용 또는 작성자가 일치하는 첫 점 메모로 이동한다. 검색어 앞뒤 공백을 빼고 대소문자를 구분하지 않는다. **이전 본문 메모로 이동**과 **다음 본문 메모로 이동**은 현재 캐럿에서 문서 순서의 인접 점 메모로 이동하고 양끝에서 멈춘다. 같은 위치의 여러 메모는 대상이 모호하므로 이동을 거부한다. 이동하면 캐럿을 메모의 본문 앵커에 놓아 기존 편집·삭제 메뉴로 이어갈 수 있다.

HWP와 HWPX의 공통 합성 문서는 서로 다른 쪽에 작성자가 다른 점 메모 두 개를 둔다. 격리 Win32 검사는 실제 메뉴와 검색 모달에서 입력·취소, 검색 결과 없음, 작성자·내용 찾기, 쪽 간 앞뒤 이동, 문서 양끝, 포커스·주소, 저장 전 원본 파일 바이트·리비전 보존, Undo 항목 미생성과 원본 재열기를 검사한다.

```powershell
$filters = 'native_point_memo_search_and_navigation_preserve_both_formats',
    'native_point_memo_modal_roundtrips_both_formats',
    'native_point_memo_delete_roundtrips_both_formats',
    'win32_menu_ids_match_only_genuine_menu_commands'
foreach ($filter in $filters) {
    cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/ad0-memo-navigation/target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

첫 묶음 실행은 검색·이동과 삭제가 통과했고, 기존 편집 검사가 공용 하니스의 `CloseDesktop` 단언에서 한 번 실패했다. 동일 바이너리를 필터별 별도 프로세스로 실행해 4/4 통과했다. 로그는 `build/rhwp-wrap/ad0-memo-navigation/cargo-memo.log`와 필터별 `*.log`에 있다. 초기 캐시 바이너리에는 최신 페이지 캐시 API가 없어 검증된 준비 소스를 작업 트리에 복사하고 `native-preview-cached-page-tree.patch`를 적용했다. 실제 한글 앱과 물리 키보드·IME는 `NOT_RUN`이다. 범위·표 셀 메모는 별도다.
