# R12 종료 취소 후 채팅 포커스

기준 `2df1ec6feaa0fb4f3459a846fab286d1130b9aac`. 기존 전체 종료 확인은 미저장 탭을 활성화하고, 취소하거나 저장에 실패하면 원래 탭으로 돌아온다. 두 번의 탭 활성화가 문서 HWND로 포커스를 이동시켜 원래 채팅 구분선의 키보드 위치를 잃었다. 원래 탭으로 복귀했고 편집기 창이 여전히 활성 상태일 때, 이전 포커스가 같은 창의 표시·활성 자식이면 그 자식으로 돌려준다. 프롬프트와 저장 경로는 그대로 사용한다.

표적 `window::window_tabs_test::r12_cancel_window_close_restores_chat_focus_with_parked_dirty_tab`은 폐기용 활성 업무 채팅과 HWP/HWPX 비활성 미저장 탭을 사용한다. 실제 `WM_CLOSE`의 취소 후 원래 탭, 채팅 구분선 포커스, 미저장 리비전, Undo 및 원본 바이트를 검사한다.

이 사이드바는 읽기 전용 채팅 기록이고 편집 중인 채팅 입력창은 별도 모달이다. 이 표적은 채팅 초안이나 원본 저장 실패 프롬프트를 실행하지 않는다. 정적 변경 검사만 통과했으며 31차 링크와 겹치지 않도록 새 앱 바이너리를 링크하지 않았다.

별도 후속 표적 `window::window_tabs_test::r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab`은 같은 HWP/HWPX 창 시료를 사용한다. 원본을 Windows 공유 모드 0으로 잠그고 소유 HWND의 실제 종료 확인에서 ‘예’, 이어지는 저장 오류에서 ‘확인’을 보낸다. 두 창을 모두 관측한 경우에만 원래 탭과 읽기 전용 채팅 구분선 포커스, 미저장 리비전, Undo 및 원본 바이트를 검사한다. 기존 제품 코드는 그대로다. 후속은 오프라인 `cargo metadata --locked --no-deps`와 변경 검사를 통과했으며 Rust 소스 타입 검사 및 실제 HWND 실행은 대기 중이다. 아래 명령의 필터를 후속 표적 이름으로 바꿔 실행한다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native r12_cancel_window_close_restores_chat_focus_with_parked_dirty_tab -- --test-threads=1 --nocapture
```

32차 `cf400506a`의 두 표적은 HWP 준비 중 `has_unsaved_changes()`에서 종료 101이었다. `WM_CLOSE` 전 실패다. `batch32-r12-owned/approved-hwnd`의 취소 stderr SHA-256은 `92ddfc2e531b62889ce0a7cd7565c914a2aa2b5806c5419810cb97c387aca6cb`, 저장 실패 stderr는 `81114bbc849707b74e19c069abf525b53735fa6d393bdebdd355745373e17180`이다. 후속은 일반 본문만 있는 합성 파일을 열고 `committed_unit`의 성공과 미저장 상태를 검증한 뒤 기존 실제 종료 경로를 실행한다. 준비 완료와 `WM_CLOSE` 반환을 따로 기록한다. 후속 타입·HWND 검증은 대기 중이다.
33차 `095eefb46`의 취소 표적은 HWP/HWPX 모두 통과했다. 잠긴 저장 실패 표적은 90초 TIMEOUT이며 실행기의 부모 stdout/stderr에 내용이 없었다. 제품 소스에서 일반 저장 확인과 파일 저장 오류는 모두 편집기 HWND를 소유자로 쓰고 `Jueony` 제목의 메시지 상자를 연다. 타임아웃 로그만으로는 어떤 상자가 멈췄는지, 제품 결함인지 판정할 수 없다.

후속 드라이버는 기존 취소 드라이버와 같은 최상위 대화상자 검색 경로를 사용하고, 정확한 소유 HWND와 단계에 필요한 버튼을 확인한다. 잠금 획득, `WM_CLOSE` 진입·반환, 두 모달의 발견을 상속 stderr에 버퍼 없이 남긴다. `WM_CLOSE`가 15초 내 끝나지 않으면 격리 자식만 종료 코드 124로 종료한다. 파일 잠금과 포커스·원본 단언은 유지했다. 후속 소스의 실행 검증은 대기 중이다.
후속은 파일을 연 직후 원본 경로 바인딩과 일반 저장의 Save As 미사용을 단언한다. G097과 같은 읽기·쓰기 공유 허용, 삭제 공유 거부 잠금으로 원본 조회를 허용하고 원자적 교체를 막는다. 잠금 중 원본 읽기 및 종료 취소 후 원본 바이트를 대조한다. 이전의 공유 모드 0으로는 초기 파일 확인에서 더 일찍 실패할 수 있었다.
34차 `5f7d057ea`의 저장 실패 표적은 HWP 원본 바인딩과 잠금 후 저장 확인 모달까지 관측했으나 저장 오류 모달 전에 내부 제한 시간 124로 끝났다. 두 형식의 일반 종료 취소는 통과했다. 후속은 같은 소유 대화상자와 실제 버튼 HWND를 확인한 뒤 동기 `WM_COMMAND`를 보낸다. 격리 시험 전용 로그로 `ask_document_change`의 반환값, 파일 오류 모달 진입 및 `save_file` 반환을 각각 기록한다. 기존 잠금, 제한 시간, 포커스 및 원본 단언은 유지했다. 정규 제품 동작은 변경하지 않았으며 후속 HWND 실행은 대기 중이다.
35차 `83396f2fd`의 HWP 로그에서 `ask_document_change returned 6`과 권한 오류 모달 진입을 확인했다. 실패 원인은 실제 원본 저장 실패가 재현되지 않은 것이 아니라 두 번째 모달을 닫지 못한 시험 드라이버에 있다. 후속은 기존 참고 자료 HWND 드라이버의 스레드 한정 CBT 및 메시지 훅 패턴을 사용한다. 소유 HWND, 제목, 정확한 본문과 예상 버튼이 모두 일치해야 응답한다. 훅은 범위를 벗어나면 해제하며 15초 감시와 기존 원본·포커스·Undo 단언을 유지한다. 제품 저장 경로 변경 및 새 링크는 없다. 후속 컴파일·실행은 대기 중이다.
별도 Win32 하니스에서 CBT 후보를 실행했다. 기존 사설 데스크톱 권한에서 훅 설치가 거절됐고 훅 권한을 임시 부여해도 두 번째 상자가 닫히지 않았다. 같은 스레드의 소유 창을 외부 시험 스레드에서 열거해 보니 권한 오류 `MB_OK`의 확인 버튼 컨트롤 ID가 1이 아니라 2였다. 진단 원시 로그 `build/r12-two-message-box/children.log`의 SHA-256은 `776ffd5d4741b04b22c02ab61e0c7f129e3837e89e4cf04155ee3b10011b2266`이다.

최종 드라이버는 사설 데스크톱에 연결한 시험 스레드가 정확한 소유·제목·본문을 확인하고 제한 시간 메시지로 실제 버튼 ID에 응답한다. 권한 오류에서만 확인 버튼 ID 2를 허용한다. 드라이버 완료 시 스레드를 합류하며 전체 15초 감시는 계속 적용한다. 같은 드라이버 소스를 잘라 링크한 소형 하니스에서 실제 두 `MessageBoxW`가 순서대로 `IDYES=6`, `IDOK=1`을 반환했다. `build/r12-two-message-box/run.ps1`로 재현하며 `final.log` SHA-256은 `349c3649873bf6ff9ea8922b92ed74843a7702f88fa602b60087f81e41b15ea1`이다. 앱 전체와 양형식 잠금 표적은 다시 링크·실행하지 않았다.
