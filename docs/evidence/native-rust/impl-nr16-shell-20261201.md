# NR-16 셸 구현 노트 · N020, N023, R12

2026-12-01. 브랜치 `claude/nr16-shell-2224b3`, 기준 `e9481b385`. 구현만 했고 Cargo 빌드·시험·Windows 실행은 하지 않았다. 아래 시험은 합본 빌드에서 처음 실행된다.

## N020 한글 대화상자 활성화 오류 재현·해결

**사용자 동작.** 모달 대화상자가 열린 동안 작업 표시줄, 자동화 도구, 다른 프로그램의 전경 요청이 비활성 상태인 문서 창을 활성화하면 키 입력이 어느 창에도 가지 않았다. 이제 문서 창이 활성화를 실제 입력을 받는 대화상자로 한 번 넘긴다. 파일 선택창과 메시지 상자처럼 문서 창이 소유한 모든 모달에 같게 적용된다.

**구현.**

- [modal_activation.rs](../../../apps/editor-native/src/modal_activation.rs)에 활성화 순서를 한 곳에 두었다. 소유 창·모달·전경·활성·포커스·세션·무결성 수준을 관찰하고, 판정한 뒤, 필요하면 한 번 새로 관찰하고 한 번 활성화한다. 활성화 뒤 다시 관찰한 증거가 같은 모달을 가리킬 때만 입력을 허용한다. 입력마다 증거를 다시 읽으며 소유 창·모달·활성 상태·포커스가 달라지면 입력 전에 거절한다. 재시도 반복과 키 주입 대체 경로는 없다.
- 입력은 대화상자에 직접 보내는 문자(`WM_CHAR`)와 기본·취소 명령(`WM_COMMAND`)뿐이다.
- [window.rs](../../../apps/editor-native/src/window.rs)의 `window_proc`에 한 줄을 추가해 `route_owner_message`를 호출한다. [main.rs](../../../apps/editor-native/src/main.rs)에 모듈 선언 한 줄을 추가했다.
- 비교용 [Observe-ModalActivation.ps1](../../../scripts/Observe-ModalActivation.ps1)은 한 프로세스의 소유 창·모달·마지막 활성 팝업·세션·무결성 수준을 JSON으로 기록한다. 읽기 전용이며 입력을 보내지 않고 창 제목을 읽지 않는다. 이 스크립트는 로컬에서 탐색기 프로세스를 대상으로 한 번 실행해 동작을 확인했다.

**합본 빌드에서 실행할 시험.**

| 시험 | 종류 |
| --- | --- |
| `modal_activation::tests::n020_active_modal_binds_without_refresh_or_activation` | 단위 |
| `modal_activation::tests::n020_inactive_modal_refreshes_once_and_activates_once` | 단위 |
| `modal_activation::tests::n020_failed_or_ineffective_activation_is_not_repeated` | 단위 |
| `modal_activation::tests::n020_policy_refuses_unsafe_targets_before_activation` | 단위 |
| `modal_activation::tests::n020_post_activation_drift_fails_closed` | 단위 |
| `modal_activation::tests::n020_every_input_rechecks_evidence_and_rejects_drift` | 단위 |
| `modal_activation::desktop_tests::n020_disabled_owner_activation_returns_to_the_owned_modal` | 격리 데스크톱 (`native-isolated-desktop-tests`) |

격리 시험은 실제 편집기 창에서 표 만들기 대화상자를 열고, 다른 창을 활성화한 뒤 비활성 문서 창에 활성화 메시지를 보낸다. 대화상자가 다시 활성화되는지, 묶인 모달에 보낸 취소 명령으로 닫히는지, 문서 창이 활성 상태로 돌아오는지 확인한다.

**못 끝낸 것.**

- 격리 시험의 활성화는 합성 `WM_ACTIVATE` 메시지다. 다른 프로세스의 실제 `SetForegroundWindow`와 작업 표시줄 클릭은 시험하지 않았다.
- 외부 환경 필요: 한글 2024 설치본에서 같은 대화상자를 열고 `Observe-ModalActivation.ps1`의 두 JSON을 비교하는 작업. 절차는 Jueony와 한글에서 각각 스타일(F6) 대화상자를 연 상태로 스크립트를 실행하고 `verdict`의 네 값을 대조하는 것이다.
- 모달이 닫힌 뒤 이전 포커스를 되돌리는 동작은 기존 흐름별 구현을 그대로 두었다.
