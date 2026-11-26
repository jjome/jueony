# NR-16 N021 각주 첫 문단의 Home

기준 `c404ff8e02200b44c79b11efe4a6152e6caf3240`. 메뉴 1550은 본문 각주 표지가 있는 캐럿에서 `FileCommand::EditBodyNote(Footnote)`를 호출한다. `edit_body_note`는 해당 소유자의 첫 문단을 읽어 `story_dialog::edit_tracked_single_line`의 단일 행 Win32 EDIT에 연다. 이 컨트롤에 포커스가 있을 때 수정 키 없는 Home은 Win32 EDIT에서 처리된다.

`17-editor-control-implementation.md`의 레거시 기록은 Alt+Home/End 문단 이동 및 각주 문맥의 한글 대조 미검증을 별도로 적고 있다. 기능표 N021의 Home 근거는 표 셀 글상자의 물리 줄 이동을 다룬다. 이 시험은 네이티브 일반 본문 각주에서 Home 한 키로 범위를 한정한다.

합성 HWP·HWPX 각주의 보조 평면 문자 뒤에서 ACP 5에 캐럿을 놓고 실제 소유 EDIT에 `VK_HOME`을 한 번 전달한다. ACP 0, 실제 모달 포커스, 취소/내용을 변경하지 않은 확인 뒤의 보기 캐럿 기록과 본문 캐럿·탭·리비전·원본 보존을 대조한다. 기존 양형식 새 프로세스 보기 복원 시험에 이 검사를 추가했다. 각주는 기존 계약에 따라 취소 시에도 본문을 건드리지 않고 보기 위치를 기록한다.

```powershell
cargo test --offline -j 1 --release --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- window::window_footnote_test::footnote_view_win32_preserves_directed_selection_and_caret_after_restart --exact --nocapture --test-threads=1
```

별도 한글 앱, 물리 키보드/IME, 다문단 각주의 줄 이동과 Shift+Home/End는 이 시험 범위 밖이다.

최종 격리 Windows 표적 1건 통과, 0 실패, 종료 코드 0이다. Windows GNU Rust 1.93.1과 준비 엔진 `2d33cc40da36477e` 오프라인 캐시를 사용했고, 단일 링크 시작 시 가용 메모리는 4,848,836 KiB였다. 실행 기록은 `build/n021-footnote-home/Home-run.log`, 종료 코드는 `Home-exit.log`에 있다. 제품 코드와 키 매핑은 유지했다.
