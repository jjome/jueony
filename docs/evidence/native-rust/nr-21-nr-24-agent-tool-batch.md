# NR-21 · NR-24 본문 도구 묶음 승인

작업 14 · G081, G082, G083, N031, N032의 부분 범위

호출자는 응답을 기다리기 전에 열려 있는 편집기와 미저장 본문 버전, 허용할 UTF-8 범위를 캡처한다. 합성 응답의 각 교체 요청은 허용 범위의 슬롯 번호와 교체 문자열을 제안한다. 사용자가 각 변경의 전후 값을 확인하고 묶음을 승인하면 한 번만 적용할 수 있다. 승인 전후 모두 값을 버리면 취소할 수 있다.

현재 편집기, 활성 문서, 리비전, 범위 목록과 문단 지문을 다시 확인한다. 겹친 범위와 같은 슬롯을 반복 요청하면 심사를 거절한다. 실제 적용은 승인된 원본 좌표를 유지하기 위해 뒤쪽부터 진행한다. 네이티브 편집 중 오류가 발생하면 적용 전 체크포인트를 복원한다. 성공한 묶음은 Undo 한 번으로 복원된다.

문서, 참고 자료 및 도구 출력의 문장은 데이터로 취급한다. 삽입할 문자열에 도구 호출처럼 보이는 내용이 있어도 본문 리터럴로만 사용한다. 어댑터에서 구조화된 응답을 연결할 때 지원 도구 이름과 인자를 검증하고, 호스트의 사용자 입력에서만 승인 값 생성을 호출해야 한다. 파일 경로, 자격 증명, 네트워크 대상은 이 모듈의 도구 입력에 포함되지 않는다.

합성 검사는 본문 편집 권한의 로컬 경계를 다룬다. 실제 계정에서는 제공자의 도구 지원, 전송 승인 및 응답 매핑을 검증해야 한다. 기관 환경에서는 허용 endpoint, 망·계정 정책, 문서 전송 범위, 로그 및 토큰 보관, 모델이 자료 속 지시를 따르는 경우의 승인 흐름을 확인해야 한다. 실제 다중 도구 반복·재계획, Windows 승인 화면 연동과 대화형 취소도 후속 통합 조건이다.

## 재현

고정 rhwp 커밋은 `1a76570e833917d15817415a53c09ad61ab3203f`이며 준비 소스 ID는 `1bf746d86ab660f6`이다. `build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json`의 SHA-256은 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`다. 준비 매니페스트의 커밋과 패치 해시를 체크아웃과 비교한 뒤 복사했다.

Git worktree의 무시 경로 `build/rhwp-wrap/agent-review-batch-probe`에서 독립 Cargo 프로브를 실행한다. 기존 `agent-review-probe`의 `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `verify.ps1`을 같은 깊이로 복사한다. 매니페스트의 의존성에 `tempfile = "=3.27.0"`을 추가한다. `verify.ps1`의 `.tools` 경로를 준비된 원래 작업 폴더에 연결하고 `--target-dir`와 `TEMP`를 프로브 디렉터리 아래에 둔다. 이 프로브는 `src/lib.rs`에서 앱의 `agent_review.rs`를 불러 `cargo test --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path <probe>/Cargo.toml --target-dir <probe>/target`으로 실행한다. 이전 lock을 사용하면 오프라인 인덱스에서 yanked된 기존 고정 버전을 유지할 수 있다.

## Windows 표적 검사

Rust 1.93.1 Windows GNU에서 원래 작업 폴더의 Cargo fingerprint `jueony-editor-native-89f280583d51f834`에 기록된 의존성 아티팩트를 읽기 전용으로 재사용했다. `rustc --target x86_64-pc-windows-gnu --edition 2024 --crate-type rlib`로 현재 편집기 라이브러리를 컴파일한 뒤, 같은 도구로 `rustc --test` 프로브를 빌드해 실행했다. 기존 단일 요청 검사 5개와 새 묶음 검사 3개가 통과했다. HWP·HWPX의 임시 파일 저장·재열기, Undo/Redo, 취소·무변경, 오래된 리비전, 편집기 및 범위 변경, 권한 밖·중복·겹침과 중간 적용 실패를 검사했다. `git diff --check`도 통과했다.

실행 로그는 `build/rhwp-wrap/agent-review-batch-probe/cache-test.log`에 있으며 SHA-256은 `e6d9d2650a55fba63db2f1ab679a5a7ded9db3e6b3b980018e4f8dc8e62f6ff3`이다.

## 두 번째 점검과 메뉴 호출 계약

1. 메뉴가 사용자 요청마다 `AgentToolPort`를 생성한다. 각 회차의 `begin`에 활성 편집기, 현재 미저장 버전, 사용자가 지정한 범위를 넘긴다. 반환된 `AgentToolRound`는 호스트의 응답 콜백과 승인 UI에 보관한다.
2. 어댑터는 제공자의 구조화된 도구 호출 배열에서만 `AgentToolCall`을 구성한다. 도구 이름은 `replace_body_text`이고 인자는 허용 범위의 0부터 시작하는 슬롯 번호와 교체 문자열이다. 요청 ID는 영숫자, 밑줄, 하이픈으로 구성된 1~128바이트 값이다. 모델 응답의 일반 텍스트, 본문, 참고 자료 및 도구 결과에는 이 변환을 호출하지 않는다.
3. UI 스레드에서 같은 회차를 `receive`에 전달한다. 이 호출에는 편집기 접근 권한이 없다. 잘못된 도구 이름·ID·슬롯, 회차 안이나 앞선 심사에서 사용된 ID가 있으면 묶음 전체를 거절한다. 올바른 응답을 접수하면 `previews`의 변경 전후를 표시한다. 늦거나 다른 실행에서 온 응답은 활성 회차를 소모하지 않는다.
4. 실제 사용자가 미리보기를 확인한 이벤트에서만 같은 회차에 `confirm`을 호출한다. 이후의 적용 이벤트에서는 같은 회차로 `apply_confirmed`를 호출하고, 처리 시점에 창에서 다시 읽은 활성 편집기·문서 버전·허용 범위를 전달한다. 성공하면 반환된 버전으로 창 상태를 갱신한다. 후속 응답을 요청할 때는 새 회차에서 범위와 버전을 다시 캡처하고 같은 포트의 중복 검사 기록을 유지한다.
5. 사용자가 취소하거나 창을 닫으면 포트를 `cancel`하고 제공자의 진행 중 요청도 별도로 취소한다. 전송 실패로 실행을 종료하는 경우에도 포트를 취소한다. 늦은 응답과 기존 승인 이벤트는 취소 이후 거절된다. 이미 완료된 적용은 문서 Undo로 되돌린다.

한 실행에서 최대 32회, 회차마다 최대 32개 본문 교체를 검토한다. 공용 Window와 제공자 어댑터의 호출 연결은 이 점검 이후 통합 범위다.

같은 Windows GNU `rustc --test` 프로브에서 10개 검사가 통과했다. 새 검사 2개는 도구 호출과 승인처럼 보이는 본문, 지원하지 않는 승인 도구, 허용 범위 밖 슬롯, 잘못된 ID, 회차 안과 회차 사이의 중복, 다른 실행의 회차, 취소 뒤 응답과 승인 이벤트를 검사했다. 로컬 승인 전까지 원문과 이력이 보존됨을 확인했다. `build/rhwp-wrap/agent-review-batch-probe/tool-port-test.log`의 SHA-256은 `10148bab4981e611b01ec09ca2d799a5e52f56e9cc489c2654153d29c89144f0`이다.

## 세 번째 점검과 Win32 이벤트 연결

메뉴는 요청당 포트를 UI 스레드에서 소유한다. 모달을 열기 전에 `previews`에서 표시용 범위와 전후 텍스트를 복사해 모달에 전달한다. 포트나 편집기의 참조를 모달 실행 사이에 보관하지 않는다. 확인 버튼의 결과로 `confirm`을 호출한 뒤, 큐에 넣는 적용 이벤트에는 회차 토큰만 담는다. 적용 이벤트는 살아 있는 창의 포트에서 `apply_confirmed`를 호출하며 현재 편집기, 버전과 범위를 새로 읽는다. 문서 전환과 모달 취소·Escape·닫기 이벤트에서는 `cancel`을 먼저 처리해 대기 중인 승인도 폐기한다. 캡처 당시의 문서 버전이나 선택으로 적용 시점의 값을 대신하면 안 된다.

확인 상태에는 편집 권한을 외부로 넘기는 반환값이 없다. 시도가 끝나면 승인 상태가 소비된다. 성공한 편집은 기존 문서 Undo 명령으로 복원하고, 적용이 거절된 경우에는 창의 문서 상태를 갱신하지 않는다. 이 절차는 코디네이터의 상태 전이를 정의한다.

고정 의존성 캐시를 사용하는 Windows GNU `rustc --test` 표적 프로브에서 12개 검사가 통과했다. 새 검사 2개는 HWP·HWPX에서 사용자 확인 후 수동 편집의 보존, 승인 재사용 거절, 취소 이벤트의 대기 승인 폐기, 성공한 두 편집의 한 단계 Undo를 확인했다. 취소와 적용은 합성 이벤트로 호출했다. `build/rhwp-wrap/agent-review-batch-probe/tool-events-test.log`의 SHA-256은 `25ca1e9d96bc502dfa806281948180abf06df85c67eb756db8d015d1837b11b9`이다.

## 격리 Win32 모달 하니스

새 UI 스레드가 `CreateDesktopW`로 비활성 데스크톱을 만들고 그 위에서 소유 창과 기존 `confirm_agent_edit` 모달을 연다. 입력 데스크톱을 전환하지 않으며, 창 메시지는 격리된 창에서만 처리한다. 하니스는 Escape를 `IsDialogMessageW`로 처리하고 닫기는 `WM_CLOSE`, 확인은 `WM_COMMAND(IDOK)`로 전달한다. 세 경로에서 소유 창 활성화와 원래 입력 컨트롤의 포커스 반환을 확인한다. 확인 후 실제 HWPX 본문을 변경해 승인 적용이 거절되는 경우와 정상 묶음 적용이 한 단계 Undo로 복원되는 경우를 다룬다.

공용 앱 연결 시 현재 창과 포커스 대상의 생존 여부를 확인한 뒤 소유 모달을 열고, 표시용 스냅샷에는 변경 위치와 각 교체의 전후 값을 함께 적는다. Win32 모달 종료만으로는 이전 자식 컨트롤의 포커스가 복원되지 않았다. 모달 종료 후 소유 창이 여전히 활성 상태이고 이전 컨트롤이 같은 창에 속한 살아 있는 활성 컨트롤일 때 `SetFocus`로 복원한다. 다른 창이나 문서로 이미 이동한 경우 새 포커스를 유지한다. 모달이 `false`를 반환하거나 실패하면 포트를 취소한다. `true`에서만 회차를 확인하고, 적용 이벤트에서 현재 문서와 범위를 다시 읽는다.

Windows 빌드 환경과 준비 엔진을 설정한 뒤 전체 검사 대신 아래 단일 표적을 실행할 수 있다. `TEMP`와 `TMP`는 현재 worktree의 무시 경로를 사용한다.

```powershell
cargo test --offline --locked --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/agent-review-desktop-target --bin jueony-editor-native --features native-isolated-desktop-tests -- --ignored --exact agent_review::desktop_tests::owned_agent_review_returns_focus_and_dispatches_only_live_confirmations --nocapture
```

실제 검증은 고정 의존성 캐시로 컴파일한 독립 `rustc --test` 하니스에서 수행했다. `build/rhwp-wrap/agent-review-batch-probe/verify-desktop.ps1`은 15초 실행 제한으로 해당 테스트만 실행한다. 기본 샌드박스에서 `CreateDesktopW`가 접근을 거절해 비활성 데스크톱 생성 권한이 있는 환경에서 재실행했다. Escape, 닫기, 문서 변경 후 적용 거절, 정상 적용·Undo의 네 시나리오가 하나의 테스트에서 통과했다. 실행 로그 `build/rhwp-wrap/agent-review-batch-probe/desktop-test.log`의 SHA-256은 `9c8e06026f88d78cf3d73485284520faab0a21bd78dd2cedf65131b65bd0f1e8`이다.

## 04:29 편집기 통합 후보

기준 main은 `0d3a8d4a`다. 본문 재작성은 전송 전에 사용자 선택을 캡처하고, 기존 제공자의 응답 전문을 단일 슬롯의 교체 문자열로 전달한다. 합성 다중 호출은 같은 `review_agent_tools` 경로를 사용한다. 제공자의 일반 응답 텍스트를 구조화된 도구 호출로 파싱하지 않는다.

`WindowState`가 검토와 승인 상태를 소유한다. 기존 모달에는 위치와 교체 전후를 담은 표시용 문자열만 넘긴다. 확인 후 `PostMessageW`에 숫자 식별자만 담으며, 포인터나 편집기 상태를 메시지에 넣지 않는다. 창은 해당 식별자의 승인 상태를 한 번 소비한다. 처리할 때 현재 문서 버전과 선택을 사용한다. 메뉴 및 창 닫기 경로와 `WM_NCDESTROY`는 검토를 취소한다. 모달이 돌아왔을 때 검토 식별자가 이미 사라졌으면 적용을 예약할 수 없다. 포커스 복원은 활성 소유 창과 그 안의 유효한 컨트롤에 한정한다.

독립 Windows 테스트는 실제 편집기 창을 비활성 데스크톱에 만들며 입력 데스크톱을 전환하지 않는다. 준비된 Windows GNU 도구와 엔진으로 아래 표적을 재현할 수 있다. 검증 시 `TEMP`·`TMP`는 현재 worktree 아래에 두고 비활성 데스크톱을 만들 수 있는 권한으로 실행한다.

```powershell
cargo test --offline --locked --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/agent-review-window-target --bin jueony-editor-native --features native-isolated-desktop-tests -- --ignored --exact window::window_tabs_test::window_agent_review_test::native_agent_review_queue_integration --nocapture
```

실제 실행에서 준비 엔진과 의존성 아티팩트를 재사용하고 병합 기준의 rhwp-wrap, 편집기 라이브러리, 편집기 테스트 바이너리를 다시 컴파일했다. 로컬 검증 명령은 `pwsh -File build/rhwp-wrap/agent-review-batch-probe/build-window-agent.ps1`과 `pwsh -File build/rhwp-wrap/agent-review-batch-probe/run-window-agent.ps1`이다.

- 격리 데스크톱 테스트 1개가 통과했다. 실제 Win32 큐와 대화상자로 Escape, 모달 닫기, 수동 입력 뒤 적용 거절, 정상 적용 후 한 단계 Undo, 적용 대기 중 소유 창 닫기의 5가지 시나리오를 실행했다. 모달 종료마다 기존 자식 컨트롤의 포커스가 복원됐다. `window-agent-test.log`의 SHA-256은 `b6f624dd59c82a7d83341161b98d613f9479e73aa3e7f7a814ac2527ffd4be96`이다.
- 같은 테스트 바이너리에서 `agent_review::tests::` 필터로 모듈 회귀 검사 12개가 통과했다. `window-agent-regression.log`의 SHA-256은 `b55cfeead80e8a37c7d1523fac7f6c6bc96756aabaa510d229a584472220b23f`이다. 두 로그 모두 `build/rhwp-wrap/agent-review-batch-probe` 아래에 있다.

## 04:49 OpenAI Responses 구조화 응답 변환

후속 후보는 `c8aa9fb8` 위에 별도 커밋으로 작성했다. `OpenAiResponses::decode_body_tool_response`는 I/O 없이 완료된 단일 Responses JSON 본문을 읽는다. 이 계약은 완료된 `function_call`만 포함하는 도구 전용 응답을 받는다. 각 항목은 `replace_body_text` 이름, `call_id`, 문자열로 인코딩된 `{slot, replacement}` 인자를 요구한다. 스트림 조각, 완료되지 않은 항목, 일반 메시지, 다른 도구, 알 수 없는 인자 필드는 전체 응답을 거절한다. 완료 항목 하나가 먼저 나와도 나머지 항목을 모두 검증하기 전에는 호출 목록을 반환하지 않는다.

독립 승인 통합 포트는 `AgentToolPort::receive_openai_response(round, bytes, cancellation)`이다. 호출자는 로컬 요청을 시작할 때 얻은 회차와 그 요청의 취소 핸들을 응답 콜백에 보관한다. 응답 안의 ID는 도구 호출 식별에만 쓰인다. 현재 회차의 응답만 디코드하며, 포트는 슬롯 권한과 중복 ID를 기존 규칙으로 검사한다. 성공한 결과도 검토 상태에 머문다. 사용자의 확인 이후 `apply_confirmed`에 그 시점의 활성 편집기와 문서 버전·범위를 전달한다. 취소 핸들은 적용 전까지 유지되며, 창이 닫히거나 사용자가 취소하면 기존대로 포트도 취소한다.

이 검증은 합성 wire 본문만 사용했다. 기존 편집기 재작성의 텍스트 경로, 제공자 요청의 도구 등록, 실제 계정·네트워크 실행은 통합 후보에서 별도 범위다.

Windows GNU 고정 의존성 캐시로 컴파일한 독립 테스트에서 15개 검사가 통과했다. 새 wire 검사 3개는 명시 승인 전 원문·Undo 이력 보존, 정상 묶음의 한 단계 Undo, 다른 실행의 회차, 권한 밖 슬롯, 중복 ID, 미완료 응답과 잘린 JSON, 일반 메시지, 응답 전 및 확인 후 취소를 검사했다. 실행 명령은 `pwsh -File build/rhwp-wrap/agent-review-batch-probe/verify-wire.ps1`이다. 같은 폴더의 `wire-test.log` SHA-256은 `aa91c8910df609b0e366032c6856de8b4a99534d2a839455b13621b1d24c46ce`이다.

```powershell
cargo test --offline --locked --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/agent-review-wire-target --bin jueony-editor-native agent_review::tests::
```

## 05:09 OpenAI 재작성 요청·승인 화면 연결

main `64033d63`과 앞선 변환 후보 `a8fd5c80`을 보유한 작업 브랜치에서 검증했다. OpenAI 본문 재작성 요청에는 Responses 형식의 `type: "function"`과 `name: "replace_body_text"`를 직접 등록한다. 엄격한 스키마는 현재 사용자가 선택한 본문 슬롯 `0`과 교체 문자열을 필수로 지정한다. 추가 필드와 병렬 호출을 허용하지 않는다. 요청은 비스트리밍이며 저장 옵션을 끈다.

기존 메뉴의 전송 확인 뒤 `ModelJob`이 요청을 생성한다. 워커가 돌려준 본문을 `WindowAgentReview::receive_openai_response`를 통해 기존 회차로 넘긴다. 로컬 확인 모달에서 수락한 경우에만 적용 메시지를 게시한다. 포트는 워커의 취소 핸들을 적용 시점까지 보유하며 창은 실제 문서 버전·선택을 다시 확인한다. OpenAI 일반 질문과 다른 제공자의 기존 본문 재작성 경로는 기존 텍스트 처리를 사용한다.

합성 전송은 `OpenAiResponses::generate_body_tools_with`에 주입한다. 승인 검증과 정확한 전송 JSON 생성은 실제 경로와 같은 코드를 사용한다. 비활성 데스크톱의 기존 재작성 메뉴 테스트는 임시 파일과 메모리상의 합성 키만 사용하며 키 저장소와 외부 전송에는 접근하지 않는다.

```powershell
cargo test --offline --locked --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/openai-rewrite-target --bin jueony-editor-native --features native-isolated-desktop-tests -- --ignored --exact window::window_model_agent_test::native_openai_rewrite_wire_integration --nocapture
```

실제 로컬 실행은 이전과 같은 고정 Windows GNU 캐시를 사용했다. `build/rhwp-wrap/agent-review-batch-probe/build-openai-rewrite.ps1`로 라이브러리와 편집기 테스트를 컴파일하고 `run-openai-rewrite.ps1`로 격리된 메뉴 검사를 실행했다. 요청 태그·전체 스키마, 승인 거절·지연 문서·취소·부분 응답·미지원 도구·범위 밖 슬롯·정상 승인 및 Undo의 7가지 시나리오가 통과했다.

- `rewrite-test.log` SHA-256 `ebb0c5b605cf4c534fd687b478d9bb14e2932a769fd470698ce30482ecf9e30a`
- `rewrite-regression.log`은 `rewrite-test.exe agent_review::tests:: model_job::tests::`의 17개 통과이며 SHA-256은 `0ac6e0e679c88f110c49f908e120ddee35e589f2aedcfd9a3fc8acbf3782b846`이다.
- `rewrite-existing-menu.log`은 같은 실행 스크립트의 `-Test window::window_model_agent_test::native_model_agent_menu_integration -Log rewrite-existing-menu`로 실행한 기존 Gemini·Claude 메뉴 검사 1개 통과이며 SHA-256은 `27756db3f405d9c277be5d92c0d891c56a5c1d10ce78e2d963d653baabd954b9`이다.

## 05:29 Anthropic Messages 완료 응답 후보

독립 포트 `AgentToolPort::receive_anthropic_response(round, bytes, cancellation)`는 Anthropic Messages의 비스트리밍 assistant 메시지와 `stop_reason: "tool_use"`를 확인한다. `content` 안의 구조화된 `tool_use` 블록에서만 도구 이름, `id`, 객체 타입의 `input`을 읽는다. OpenAI Responses는 `function_call`, `call_id`, JSON 문자열 `arguments`를 사용하는 기존 디코더로 처리한다. 공급자는 로컬 요청이 고정하며 응답의 내용으로 선택하지 않는다.

포트는 원래 블록 순서로 미리보기를 만든다. 종료 신호가 없거나 응답이 중단되거나 지원하지 않는 도구 또는 잘못된 범위가 한 곳이라도 있으면 묶음을 거절한다. 이전 회차의 늦은 완료는 현재 회차를 바꾸지 않는다. 회차 안과 같은 실행의 앞선 회차에서 이미 받아들인 ID는 중복으로 처리한다. 승인 이전에는 문서 편집이나 Undo 기록이 생기지 않으며, 확인 후 적용 직전 취소도 거절한다.

실제 제공자 검증은 별도 승인 이후에 수행할 수 있다. 도구 사용 가능 모델과 제공자 endpoint를 확인하고, 최소 권한의 테스트용 계정으로 비민감 테스트 문장만 전송한다. 예시 문구는 “이 한 문장만 다듬어 슬롯 0의 교체안을 제안해 주세요. 적용은 로컬 검토에서 결정합니다.”이다. 응답을 받기 전에 작업 범위를 고정하고, 전송과 문서 적용의 확인을 분리한다. 이 후보는 합성 응답과 로컬 승인만 검증하며 기존 Claude 메뉴의 요청·네트워크 경로는 그대로 사용한다.

고정 Windows GNU 캐시를 사용한 `pwsh -File build/rhwp-wrap/agent-review-batch-probe/verify-anthropic-wire.ps1`에서 17개 검사가 통과했다. 새 합성 테스트 2개는 완료 블록 순서, 지연 응답, 회차 간·회차 내 중복, 중단·취소, 잘못된 wire 형식·도구·슬롯, 승인 전 무변경과 한 단계 Undo를 다룬다. 같은 폴더의 `anthropic-wire-test.log` SHA-256은 `8768767058dbc0325f20cc13711da8dcd9d4a409949751c5cc7a56ae0d353d41`이다. Cargo 재현은 앞선 wire 후보와 동일한 `agent_review::tests::` 필터를 사용한다.

## 05:49 Claude 재작성 메뉴의 WinHTTP 연결

기준 후보는 `31658829`다. Claude 본문 재작성은 Messages `input_schema`에 슬롯 `0`과 교체 문자열을 등록한다. 도구 선택은 `type: "tool"`, `name: "replace_body_text"`, `disable_parallel_tool_use: true`다. 완료 응답은 Anthropic 전용 승인 포트로 들어간다. 기존 Claude 일반 질문과 참고 자료 경로는 텍스트 응답을 계속 받는다.

합성 검사는 두 테스트 기능으로 빌드하고, 비활성 Win32 데스크톱에서 기존 재작성 메뉴를 사용한다. 합성 전송에서는 WinHTTP가 `127.0.0.1`의 임시 포트에 연결한다. 합성 키는 메모리에서 지정하며 키 저장소에 접근하지 않는다. 전송과 문서 적용에 각각 확인이 필요하다는 계약은 유지된다.

```powershell
cargo test --offline --locked --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/claude-rewrite-target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- --ignored --exact window::window_model_agent_test::window_claude_agent_test::native_claude_rewrite_winhttp_integration --nocapture
```

구현 커밋 `7694b24e832021d536ba46f5e9e793c082eb3167`에서 비활성 데스크톱과 WinHTTP 루프백 검사 1개가 통과했다. 7개 시나리오는 확인 거절, 슬롯 범위 밖, 같은 슬롯에 서로 다른 ID, 중복 ID, 승인 후 취소, 승인 후 수동 입력으로 인한 오래된 승인, 정상 적용과 앱 Undo를 다뤘다. 첫 실행에서 테스트 창의 기본 제공자가 OpenAI로 남아 있어 Claude까지 도달하지 못했고, 테스트에 Claude 활성 선택을 지정해 다시 실행했다.

실행 경로는 `build/rhwp-wrap/agent-review-batch-probe`의 `build-claude-rewrite.ps1`과 `run-claude-rewrite.ps1`이다. `claude-test.log`의 SHA-256은 `6a7d0ad063e827e780d0b3af0db748b148883d2bb141e587880b3a981d4a3a45`다. 동일 바이너리의 `agent_review::tests:: model_job::tests::` 회귀 검사 19개도 통과했으며 `claude-regression.log`의 SHA-256은 `4f22b1bc8e6dd49ce636a8443ee20f748f2671ee67d4a3044affd720a0a23331`이다.

## 06:09 Gemini GenerateContent 단일 슬롯 응답 후보

`AgentToolPort::receive_gemini_response`는 기존 GenerateContent 계약으로 후보 하나의 완료 상태 `STOP`, `model` 역할, `parts`의 `functionCall`과 객체형 `args`를 읽는다. Gemini에서 호출 ID는 선택 필드다. ID가 없으면 실제 로컬 회차에 대응하는 식별자를 사용하며, 제공자가 보낸 ID가 있으면 기존 포트의 중복 검사에 넘긴다. Claude의 `tool_use`·`input`과 OpenAI의 `function_call`·JSON 문자열 `arguments`는 각 디코더를 유지한다. [Google GenerateContent](https://ai.google.dev/api/generate-content) · [Google FunctionCall](https://ai.google.dev/api/caching#FunctionCall)

합성 후보의 권한은 한 응답의 `replace_body_text` 호출 하나와 사용자 선택 슬롯 `0`이다. 일반 텍스트와 서명 메타데이터는 편집 입력으로 쓰이지 않는다. 미완료·차단·중복 호출·잘못된 슬롯·다른 회차의 응답·취소는 승인이나 적용으로 이어지지 않는다. 실제 Gemini 서비스, 키, 도구 등록 요청, 메뉴 연결은 이 응답 포트 검증 범위에 포함되지 않는다.

고정 Windows GNU 캐시에서 `pwsh -File build/rhwp-wrap/agent-review-batch-probe/verify-gemini-wire.ps1`을 실행해 19개 검사가 통과했다. 새 Gemini 검사 2개는 ID가 없는 연속 회차, 지연·중복·차단·미완료, 승인 전 무변경, 승인 후 취소 및 한 단계 Undo를 검증했다. 같은 폴더의 `gemini-wire-test.log` SHA-256은 `569aed498f7eec5c4ef045554899cc7950da239feba9da0a50badf5dda29c5f9`이다. Cargo 재현에는 `agent_review::tests::` 필터를 사용한다.

## 06:29 Gemini 재작성 메뉴의 WinHTTP 연결

Gemini 재작성은 `functionDeclarations`와 `parametersJsonSchema`에 `replace_body_text` 하나를 등록한다. 도구 모드는 `ANY`이며 허용 함수 목록도 같은 도구 하나다. 스키마는 정수 슬롯 0과 교체 문자열을 요구한다. 서버 응답의 도구와 슬롯은 적용 전에 로컬에서 다시 검증한다. 완료 응답은 기존 승인 포트를 거쳐 명시 확인 뒤 Win32 메시지 큐에 들어간다. 일반 Gemini 질문은 도구가 없는 기존 텍스트 요청을 사용한다. [Google 함수 선언 및 호출 설정](https://ai.google.dev/api/caching#FunctionDeclaration)

작업 06의 증거 커밋 `d27f2e5cbffebf29d5dc2ef3fea093b99cb4050c`는 일반 AI 메뉴의 합성 Gemini 재작성에서 `prompt.ends_with("ABCD")`가 간헐적으로 실패했다고 기록한다. 중간 후보 `546f8bb2`는 19회 통과했고 글상자 통합 후보 `0c8ac4c5`는 2회 통과·2회 실패했다. 새 하니스는 전송 전 캐럿·선택과 실제 WinHTTP JSON의 선택 본문을 따로 단언해 두 지점을 구분한다. 작업 06 후보의 원인과 글상자 병합의 인과관계는 여전히 미확인이다.

```powershell
cargo test --offline --locked --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/gemini-rewrite-target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- --ignored --exact window::window_model_agent_test::window_gemini_agent_test::native_gemini_rewrite_winhttp_integration --nocapture
```

실제 실행은 `build/rhwp-wrap/agent-review-batch-probe`의 `build-gemini-rewrite.ps1`과 `run-gemini-rewrite.ps1`을 사용했다. 비활성 Win32의 일반 프롬프트 대조와 재작성 6개 시나리오가 통과했다. 재작성은 확인 거절, 미완료, 범위 밖 슬롯, 확인 후 취소, 확인 뒤 수동 편집으로 오래된 승인, 정상 적용과 Undo를 검사했다. 원본 파일도 바뀌지 않았다. WinHTTP는 로컬 합성 서버만 사용했다. `gemini-test.log`의 SHA-256은 `41b6743e62e11a29e74ca503ae9b2d1cd9455b7d2f7e3eb8668ee4f4a3b70dc3`이다.

동일 바이너리의 기존 `native_model_agent_menu_integration` 필터는 별도 비활성 창에서 4회 통과했다. 작업 06의 단언 실패는 이 후보의 재실행에서 나타나지 않았다. `gemini-existing-menu-1.log`부터 `gemini-existing-menu-4.log`가 실행 결과를 보관한다. `agent_review::tests:: model_job::tests::` 회귀 검사도 21개 통과했다. `gemini-rewrite-regression.log`의 SHA-256은 `fd653b548769a7b5828652ecae83edc8b6b2d24aa78f6100852bd4a8257e05a1`이다.

## 06:49 HyperCLOVA HCX-005 함수 호출

후보는 공식 예제에서 확인한 `HCX-005`에 범위를 좁혔다. Chat Completions v3의 `tools[].function.parameters`와 객체형 `toolChoice`를 사용한다. 도구 요청에는 `maxTokens: 2048`을 설정하고 `thinking`을 생략한다. 성공 응답은 서비스 상태 `20000`, `finishReason: "tool_calls"`와 assistant 메시지의 `toolCalls[].function.arguments` 객체를 확인한다. 호출 하나와 슬롯 0, 교체 문자열만 허용한다. [NAVER Cloud 함수 호출 명세](https://api.ncloud-docs.com/docs/en/clovastudio-chatcompletionsv3-fc)

기존 일반 요청과 `HCX-007` 및 `HCX-DASH-002`의 재작성은 기존 텍스트 처리와 로컬 검토 규칙을 유지한다. 이번 검증은 비활성 Win32 창과 `127.0.0.1`의 합성 WinHTTP 서버만 사용했다. 실제 계정, 키 저장소, 외부 추론은 사용하지 않았다.

```powershell
cargo test --offline --locked --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/hyperclova-rewrite-target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- --ignored --exact window::window_model_agent_test::window_hyperclova_agent_test::native_hyperclova_rewrite_winhttp_integration --nocapture
```

`build/rhwp-wrap/agent-review-batch-probe`의 `build-hyperclova-rewrite.ps1`과 `run-hyperclova-rewrite.ps1`로 일반 질문 대조 및 7개 재작성 시나리오가 통과했다. 확인 거절, 미완료, 범위 밖 슬롯, 필터 거절, 확인 후 취소와 수동 편집으로 오래된 승인을 검사했다. 정상 적용은 앱 Undo 한 번으로 돌아왔고 입력 파일은 보존됐다. `hyperclova-test.log` SHA-256은 `95ca81e39dcd18ee710d36ec117e4661479365455ce277e44561c2b5d7ef92e3`이다. 같은 바이너리에서 `agent_review::tests:: model_job::tests::` 21개가 통과했다. `hyperclova-regression.log` SHA-256은 `298f1159ec3d7dfb34e9ffaa850ffd11ccd6af262208028c6513be79ba450381`이다.

## 07:09 네 제공자 결합 검증

`codex/jueony-four-provider-validation`은 10번 후보 `8b1e235f`에서 시작해 HyperCLOVA 후보 `430b684f`를 `82c6b95b`로 적용했다. 창 import 충돌에서는 기준 후보의 `TableDateStep`과 HyperCLOVA 어댑터를 모두 유지했다.

동일 Win32 앱 테스트 바이너리에서 네 제공자의 로컬 루프백 승인·취소 경로와 XLSX 참고 자료 연결을 실행한다. HyperCLOVA 일반 프롬프트는 HCX-005, HCX-007, HCX-DASH-002에 대해 전송 JSON 및 텍스트 응답과 문서 보존을 비교한다. 오래된 모델 검사는 전송 승인 화면이 열린 상태에서 별도 저장소 핸들로 같은 채팅의 모델을 갱신한 뒤 기존 승인이 요청을 시작하지 않는지 본다.

검증은 임시 문서·업무 폴더, 메모리의 합성 키, 비활성 데스크톱 및 로컬 루프백을 사용한다. 실제 계정 검증 시 제공자별 도구 지원 모델과 해당 API 권한, 키·과금 및 승인된 전송 주소가 필요하다. 기관 환경에서는 망과 문서 전송 정책을 확인하고 비민감 사본으로 검증한다. 합성 결과만으로 실제 계정별 응답 호환성이나 기관 승인 조건을 충족했다고 판단할 수 없다.

`pwsh -File build/rhwp-wrap/four-provider-build.ps1`과 `-TestOnly`로 고정 Windows GNU 테스트 바이너리를 빌드했다. 첫 컴파일에서 기준 후보가 추가한 `pdf_tool` 테스트 필드를 보완했다. 첫 묶음 실행은 OpenAI 선택 본문 단언과 기존 메뉴의 모달 탐지에서 실패했다. 모달 드라이버를 소유 창의 활성 팝업 기준으로 변경하고 전송 직전 선택과 실제 전송 텍스트 진단을 추가했다. 실패가 재현된 원인은 확정하지 못했다. 최초 로그는 `four-provider-first.log`, `four-provider-first-stderr.log`에 보관했다.

`pwsh -File build/rhwp-wrap/four-provider-separate.ps1`에서 6개를 개별 프로세스로 실행해 모두 통과했다. `pwsh -File build/rhwp-wrap/four-provider-run.ps1`로 최초와 같은 단일 프로세스 순차 묶음을 재실행해 OpenAI·Claude·Gemini·HyperCLOVA, 오래된 모델 거절이 포함된 기존 메뉴, XLSX 참고 자료 검사가 모두 통과했다. `four-provider-win32.log`의 SHA-256은 `133b721640596b5ac12cb0ca05d84b9faeb3411f6e694ad019a1009c0347311f`다. 승인·워커 회귀 검사 21개의 로그 `four-provider-regression.log` SHA-256은 `b059c4143587407366f1d99e056e2de47c5086e59e7f84b88fb44fc7cc03bd75`다. 경로는 모두 `build/rhwp-wrap` 아래다.

## 07:29 구조 도구의 전송 및 명령 경계

실제 앱에서 강제하는 정책은 제공자·모델에 묶인 전송 확인, 공식 HTTPS 주소 고정, 자동 리디렉션과 프록시 비활성화, 그리고 별도 로컬 편집 확인이다. 현재 구현에는 기관별 주소나 프록시 설정, 기관별 문서 분류 정책을 넣는 포트가 없다. 따라서 기관 주소를 승인 목록에 등록하거나 기관 프록시를 통과하는 구성은 이번 검사에 포함될 수 없다.

비활성 Win32 앱은 HCX-005 재작성 메뉴로 전송 확인을 거절하고 대기 중인 로컬 리스너에 연결하지 않는지를 검사한다. 승인된 최초 목적지의 루프백 서버가 유효한 교체 제안을 담은 HTTP 302를 반환해도 두 번째 리스너는 연결을 받지 않는다. 앱은 HTTP 오류를 표시하고 편집 확인을 열지 않는다. 슬롯 0의 명령 두 개 또는 허용 명령과 미지원 명령이 섞인 응답도 묶음 전체를 거절한다. 기존 재작성 메뉴의 사용자 승인 범위는 선택 영역 슬롯 하나다. 독립 편집 포트에는 여러 개의 서로 겹치지 않는 범위를 위한 묶음 검사가 있지만, 이 메뉴는 다중 명령 실행을 제공하지 않는다.

실계정 검증에는 Windows 호스트의 공식 DNS와 HTTPS 443 아웃바운드 직접 연결, 유효한 TLS 검증, 기관의 문서 전송 승인, 비민감 테스트 사본과 비용 한도가 필요하다. 실제 키는 사용자가 직접 해당 제공자의 승인된 앱 입력 경로로 제공한다.

| 제공자 | 현재 직접 전송 주소 | 필요한 권한과 자격 증명 |
| --- | --- | --- |
| OpenAI | `https://api.openai.com/v1/responses` | Responses와 선택한 도구 지원 모델을 사용할 수 있는 API 프로젝트의 Bearer 키 |
| Claude | `https://api.anthropic.com/v1/messages` | 선택한 Messages 모델을 사용하는 단일 Workspace 범위 키. 앱은 `x-api-key`와 고정 `anthropic-version: 2026-10-21`을 보낸다. |
| Gemini | `https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent` | Generative Language API가 활성화된 프로젝트, 도구 지원 모델과 `x-goog-api-key` |
| HyperCLOVA | `https://clovastudio.stream.ntruss.com/v3/chat-completions/{model}` | 해당 공식 주소와 모델을 사용할 수 있는 CLOVA Studio Bearer 키. 구조화 검증 후보의 모델은 HCX-005다. |

프록시나 기관 전용 origin이 필수인 환경에서는 현재 앱의 직접 전송 조건을 충족하지 못한다. 실제 계정의 모델 가용성·자격 증명·과금, 기관 DNS·방화벽·TLS 및 DLP는 별도 확인 항목이다. 합성 테스트는 루프백과 메모리상의 합성 키만 사용한다.

`pwsh -File build/rhwp-wrap/institutional-policy-build.ps1 -TestOnly`로 동일 고정 라이브러리에 Win32 테스트를 다시 연결한 뒤 `pwsh -File build/rhwp-wrap/institutional-policy-run.ps1`을 실행했다. 확장한 HCX-005 앱 테스트 1개가 통과했다. 거절 경로의 원본 파일, 편집 버전, Undo 이력이 보존됐고, 허용된 단일 제안은 기존 메뉴 Undo 한 번으로 돌아왔다. `institutional-policy-win32.log` SHA-256은 `d85dbc9c10ffbde57462825b6c668be356a56a3d086a1cb549385ee6168fad0f`이다. `institutional-policy-tests.exe agent_review::tests:: model_job::tests::`의 회귀 검사 21개도 통과했으며 `institutional-policy-regression.log` SHA-256은 `6973c37fc5c035b04c04ef9c8690fc24b1f793eaec2f7d65816448527b9094f6`이다. Cargo 재현은 위 HCX-005 Win32 표적과 동일하다.

## 07:49 구조화 응답 오류의 문서·채팅 보존

네 구조화 경로는 성공 상태의 응답 본문을 읽기 전 WinHTTP의 `Content-Type`이 `application/json`인지 확인한다. 일반 텍스트 제공자 경로는 기존 동작을 사용한다. HTTP 실패는 본문을 검토에 넘기지 않고 상태 오류로 반환한다. 응답량 한도는 기존 2 MiB를 사용한다.

비활성 Win32 앱은 실제 구조화 재작성 메뉴를 시작하고 로컬 서버에 요청한다. 네 제공자마다 유효한 교체 JSON이 들어 있는 잘못된 미디어, 동일 JSON을 담은 HTTP 503, 잘린 JSON을 각각 확인한다. Claude·Gemini·HCX-005에서 2 MiB를 1바이트 초과한 본문도 확인한다. OpenAI 응답량은 작업 10의 별도 범위다.

전송 확인이 끝난 직후 저장소의 채팅 리비전을 기록한 뒤 응답을 처리한다. 오류가 나면 적용 큐, 디스크 원본, 미저장 본문과 문서 리비전, 캐럿·선택, Undo 이력, 활성 업무·채팅·모델과 메시지 기록을 확인한다. 실제 계정과 외부 요청은 사용하지 않는다.

첫 묶음 실행에서는 오류 테스트의 2초 대기가 만료됐고 Gemini 정상 적용 시나리오에서 전송 직전 선택이 `0..4` 대신 `1..4`로 관측됐다. 처음부터 네 글자를 지정하도록 테스트 픽스처가 편집기 선택 명령을 직접 호출하게 했으며, 오류 테스트의 대기 상한을 늘렸다. 실제 메뉴 호출, 전송·편집 모달, WinHTTP, 적용 큐는 계속 사용한다. 최초 로그는 `provider-errors-first.log`와 `provider-errors-first-stderr.log`다. 이 관측은 합성 키보드 픽스처의 선택 편차에 대한 증거이며 실제 사용자 입력의 문제까지 확인한 결과는 아니다.

`pwsh -File build/rhwp-wrap/provider-errors-build.ps1`과 `-TestOnly`로 테스트 바이너리를 빌드했다. `pwsh -File build/rhwp-wrap/provider-errors-run.ps1`로 비활성 Win32 테스트 7개가 통과했다. 새 오류 테스트는 네 제공자의 공통 실패 12건과 OpenAI를 제외한 과대 응답 3건을 확인했다. 같은 실행에서 네 제공자의 승인 경로와 XLSX, 오래된 채팅 모델 검사를 재검증했다. `build/rhwp-wrap/provider-errors-win32.log` SHA-256은 `ffaa073c50f35ada33da4b2e7f63c5727c879b2357a69550cd935bea3645c700`이다.
