# NR-26 26차 Windows 통합 검수 준비

로컬 main 4309d343268683fcbfdeffa31fd7b1c8407978c5에 e9aff32c0229cbae810b7174ebe34145e27916f0과 ed6b2fd21e0a02a4b0d23bacf787ab76237a1df8를 순서대로 충돌 없이 적용했다. 고정 후보 2aadf79e856113cb3e0bcc90e2c6a53eb92a5c88, 트리 9b3d86dc76fe8a1b4e5129449833c00aedbb8871. git diff --check 통과. 각주와 AI 이력 관통 후보는 이 기준에 없다.

공식 257패치 ccf528d99a449241, upstream 1a76570e833917d15817415a53c09ad61ab3203f 및 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 대조했다. 25차와 공식 패치·Prepare 스크립트·Cargo.lock이 같다. 메뉴 ID 294개 중복 0. 25차 완료 영수증의 471개를 재대조하고 확대 모듈 로그·EXE·원시 출력·시료까지 597개를 보존 영수증에 기록했다. 합성 시료 네 파일은 기존 SHA-256과 일치하며 전용 경로에 읽기 전용 복사했다.

25차 확대 결과는 별도다. document_compare.rs:827:9의 기존 ID 중복 전제 단언 한 건이 실패했고 실제 비교·소유권 단언까지 도달하지 않았다. 26차 큐에는 해당 fixture 수정이나 재실행이 없다. 25차 다른 확대 결과 98건 통과·2건 기본 ignored와 원시 로그를 그대로 보존한다.

| build/nr26/batch26 입력 | SHA-256 |
| --- | --- |
| product.tar | 4432b4c8a9c0d03b7d8fbb723f4d9aa88f8f3b5a838f3a1ff6e02417d1251702 |
| preserved-before.json | da665a38b437bc253e843d52cf5659c6fb9f5021c44ed0a0aaff4c88336778e6 |
| fixture-before.json | c9b6f7d2c06450858afbdc4614374141c93bc33500818fe4585550147984bf04 |
| menu-check.log | f3dc745a18cc7c733934e60d1abdc1467898c57061f94882e8e03b665271340b |
| run-core.ps1 | 5789661e98ff612ef369a4456364f97114fd90ea6f84f338aac98f0a9726e812 |
| run-hwnd.ps1 | a215cab28581840a0f0945c570f8687310b353dea500c0fe6599d78e0824f5b7 |

예상 HWND는 native_openai_n005_hwp_3x2, native_openai_n005_hwp_2x3, native_openai_n005_hwp_2x2, n023_narrow_dpi_releases_hidden_chat_splitter_capture, native_chat_pane_width_keyboard_mouse_and_restart, g111_tab_close_does_not_publish_zoom_after_a_workspace_switch다. N023은 기존 포커스·캡처·설정에 더해 업무 트리 역할과 F6 AI 구분선의 MSAA 이름·버튼 역할·집중 상태를 확인한다.

동일 오프라인 Windows GNU release 일반·격리 cargo check --locked --offline --jobs 1, 257 저메모리 단일 앱 링크, --list와 별도 폐기 프로세스의 정확 필터를 준비했다. 스크립트 구문 통과. 고정 계획 회신 시점에는 타입·링크·--list·실제 HWND를 실행하지 않았다.
