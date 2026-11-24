# NR-11 G120 서식 대화상자의 적용 대상 검증

기준 커밋은 `9d255e6e06766b96e3ba48f92356bef4ff174d3b`다. 글꼴과 문단 스타일의 기존 엔진 조회·범위·리소스 검사를 유지한다. Win32에서 선택한 내용을 반영하기 직전에 편집기 인스턴스, 문서 버전과 열린 경로, 캐럿과 선택 시작점, 활성 문서 탭, 업무 ID와 저장된 업무 리비전을 다시 비교한다. 대상이 달라졌거나 업무 상태를 다시 읽을 수 없으면 한국어 안내를 표시하고 편집 명령을 실행하지 않는다. 글꼴, 문단 스타일 적용·생성, 문단 번호·글머리표·탭 설정이 이 검사를 사용한다. 문단 탭 명령은 기존 메뉴 ID로 진입하며 다른 서식 명령과 같은 모달 및 편집 경로를 사용한다.

## Windows 재현

Rust 1.93.1 Windows GNU와 로컬 LLVM-MinGW, 준비된 rhwp 소스를 사용했다. 준비 매니페스트의 고정 커밋 `1a76570e833917d15817415a53c09ad61ab3203f`, 소스 ID `51a97fdb577378f1`, 패치 254개의 SHA-256을 확인했다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_formatting_dialogs_reject_stale_targets_in_both_formats native_paragraph_tab_dialog_preserves_caret_and_neighbor_in_both_formats body_style_menu_applies_and_cancels_through_win32 font_menu_recent_fonts_round_trip_through_win32 native_character_bullet_popup_preserves_numbering_styles_and_history native_paragraph_numbering_dialog_applies_and_clears_in_both_formats body_style_creation_and_popup_application_have_separate_history g019_ the_com_sink_reenters_for_an_async_write_and_the_composition_stays_staged --nocapture --test-threads=1
```

테스트는 격리 Win32 데스크톱에서 `WM_COMMAND`로 실제 메뉴를 열고 팝업 입력이나 대화상자 버튼으로 응답한다. HWP와 HWPX에서 글꼴 및 문단 탭의 취소·적용, 변경 직전 선택과 이모지 범위, 저장 후 재열기 및 Undo를 확인한다. 타이머 콜백은 모달이 열린 사이에 같은 문단의 선택, 같은 업무의 리비전, 열린 파일, 활성 탭 또는 본문 버전을 바꾼 뒤 확인을 누른다. 오래된 적용이 버전이나 이력을 추가하지 않는지, 글꼴 기록이 생기지 않는지, 다른 문단과 입력 파일의 바이트가 유지되는지를 검사한다. 문단 탭은 Undo/Redo 후 같은 형식에서 탭 정의와 이웃 문단을 대조한다.

최종 결과는 **11개 통과, 실패 0개**다. 스타일 생성·적용, 문단 번호·글머리표와 합성 TSF 조합의 포커스·셀·탭 전환 회귀 검사도 통과했다. 실행 로그는 `build/rhwp-wrap/stale-formatting-win32.log`에 있다. 테스트는 합성 업무 프로필을 사용한다. 실사용 한글 IME 조합, 외부 한컴 앱 재열기, 대화상자가 열린 동안의 외부 파일 덮어쓰기, 구역 기본 탭 간격 창은 이번 범위에서 검증하지 않았다.
