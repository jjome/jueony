# NR-16 G015 네이티브 문서 집중 보기

기준은 `05d11836a4fbdad98ac221ab650f3a27b2c74308`, 검증 구현은 `aa67703fd6c047d20cff3fceecde5c428a8bae1c`다. 보기 메뉴의 ‘문서 집중 보기’ 또는 Ctrl+Shift+F6으로 문서 집중 상태를 전환한다. 읽기 전용 채팅 기록 패널에서 단축키를 눌러도 문서로 포커스가 돌아간다. 집중 모드를 해제하면 앞서 열려 있던 기록 패널과 그 너비를 복원한다. 이미 닫혀 있던 패널은 계속 닫힌다. 업무 메뉴에서 패널을 직접 열면 집중 모드를 종료한다.

집중 상태와 패널 표시 요청은 기존 ViewPreferences 프로필의 `chat-pane-view-v1.txt`에 저장한다. G013 너비 파일은 계속 별도로 사용한다. 설정이 없는 기존 프로필은 평소 방식으로 열리고, 표시를 요청한 프로필은 재실행 때 현재 업무의 채팅 기록을 연다. 업무 관리 후에는 현재 업무·채팅으로 기록을 다시 조회한다. 문서 엔진, 탭의 편집 상태와 모델·자료 승인 경로는 기존 구현을 사용한다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`과 로컬 오프라인 캐시를 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

비활성 Win32 데스크톱과 필터별 임시 프로필에서 테스트 바이너리에 `--nocapture --test-threads=1`을 전달했다. 기본 제외 모달과 합성 WinHTTP 테스트에는 `--ignored`를 추가했다. 집중 보기 표적은 `native_document_focus_view_preserves_both_formats_and_restarts`다.

HWP·HWPX에서 메뉴와 키 입력, 모달 상태 차단, 포커스 복귀, 캐럿·리비전·원본 바이트 보존, Ctrl+Tab, TSF 뷰포트 너비를 확인했다. 같은 프로필에서 두 차례 재실행하여 먼저 집중 상태를 복원하고, 이어서 집중 해제 뒤 열린 패널과 이전 너비가 다시 복원되는 것을 확인했다. 실제 물리 IME, 고DPI 모니터 간 이동, 실제 기관 정책·공급자 접근 및 전체 Cargo 타깃은 이번에 실행하지 않았다.

일반 릴리스와 격리 표적 모두 종료 코드 0이었다. 표적 25개에서 34건이 통과했다. G013 너비 재실행, 기존 업무 전환과 채팅 기록 저장 승인, 임시 자료·질문 검색, 합성 N045, 네 공급자 WinHTTP, 본문 적용·Undo, G068 복구 바이트 거절도 다시 확인했다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `g015-final-release.log` | `e91680af1b5298bd193f004788f511872aac4c283eddbbae5967037abcbb994a` |
| `g015-final-featured.log` | `84f618d99741881d70e451a764b54dfd5bdbe0ebc2194b6b2a4a9afb34b94e1f` |
| `g015-final-win32-status.log` | `fe0f7775c8396aa58025db61de735767f07b436db963aa8519dffc3f4d0a5085` |
| `g015-final-focus.log` | `b7d895e3b30cbceb1b02fddebcbf0b8e9ab8998a5fc49bbe4374b6d20aa6aba7` |
