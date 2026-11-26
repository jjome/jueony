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

## 비교 시험 보완 포함 최종 실행

준비 후보에 93960c97595cc810dd8d8e87e60b36efb8f46865만 추가했다. 고정 237156d3a95980e3424a969215eeb4ef3e74b214, 트리 4a84b10d0438e2892543eeb2bdd3673895b8c1e6. 최신 main의 비GUI 근거만 추가한 커밋은 실행 소스에 섞지 않았다. 공식 257 엔진과 Cargo.lock, 메뉴는 준비본과 같다. 잠긴 오프라인 Windows GNU 일반·격리 타입, 저메모리 단일 앱 링크와 목록 생성이 종료 0이었다. 링크 시작 가용 물리 3,725,975,552바이트, 커밋 여유 32,099,622,912바이트, 경합 컴파일러 0개.

등록 848개 중 정확 HWND 6개를 별도 폐기 프로세스로 실행했다. HWP 3×2·2×3·2×2 세 건, 채팅 폭, G111이 통과했다. 실패 1건, 미등록·시간 초과 0. R12/N023은 F6 후 Win32 GetFocus가 구분선이며 MSAA 이름이 AI 채팅 영역 너비 조절, 역할이 ROLE_SYSTEM_PUSHBUTTON임을 확인한 뒤 window_chat_pane.rs:924:17의 MSAA STATE_SYSTEM_FOCUSED 마스크 0과 기대 비영 값 비교에서 종료 101이었다. 좁은 창의 캡처·해제 단계는 미도달이고 실보조기기는 미실행이다.

별도 동일 후보 라이브러리 document_compare:: 등록 8건을 기본 ignored 정책과 --test-threads=1로 실행해 8/8 통과했다. 기존 25차 실패의 대체 표적 validity_is_bound_to_each_open_host_with_distinct_ids_and_equal_revisions는 서로 다른 문서 ID와 같은 리비전, 옳은 소유자에서 공개 비교, 양쪽의 잘못된 편집기 및 닫힌 문서 거절을 실제 확인했다. 실패·ignored는 0이다. 기존 597개에 준비 기록 11개를 더한 608개와 새 합성 시료 네 개를 실행 전후 대조했다.

| build/nr26/batch26-final 산출물 | SHA-256 |
| --- | --- |
| product.tar | a22034950a2d992f170417b6619c78d2c5dd6dbeff99f2e22425579ca3f61d3b |
| isolated-app-tests.exe | 4baf803088fe703904b78e4e830a441616f7147e132bf5f7c52731ebf489eb9a |
| type-regular.log | bb2f07a033b362d385521564cc83e36233a52671db5365d70f117b4499e68d25 |
| type-isolated.log | 2f826b367c460e65813e8b78846a841cdbba1969093483ce64159fcd1c84e90d |
| cargo-test.jsonl | f14992f056df8b001832ed7b23d935e0726456ca527d645ef6fe4a33b1cf7cd3 |
| test-list.log | ebf1f551eede0283b62cef7f1eaede4da1d02c04e4aa8454882c6496078b380b |
| hwnd-driver.log | 147fc0a36ce40485ab00e8109ef6f7bc1ec63ce8731fb08281ae96bef7d265b2 |
| N023 stderr | d21904d2fd5491443d1b8d0f05b6a6c7ac99e2d88aa0a59f2f81bcbbecef0a99 |
| optional-lib.exe | a47fce416c3bce545fc7d7cd8da1aa520388ba54b0cc33e19a569dbe4783f468 |
| document-compare.stdout.log | 4b67124813108e305140ed8c6775b0d56c86a6537409fc52fa02d8de31e5c164 |
| preserved-before / after / after-optional.json | 0a4f9f380aae8f59c5ede2ecfd1d5253965df7ede9ba90a411550a9b3fe5e06f |
| fixture-before / after.json | a2a773eef2ddbfa984b5ff23d427d3c37c51cdfd6363335025e929c7990eddca |

정규 설치, 한글 2024, 운영 계정·외부 모델 및 물리 장치는 미실행이다.

## 동일 EXE의 N005 방향 확대 회귀

고정 237156d3a95980e3424a969215eeb4ef3e74b214의 기존 EXE 4baf803088fe703904b78e4e830a441616f7147e132bf5f7c52731ebf489eb9a로 8/8 통과했다. 각 --list 등록명을 --exact --include-ignored --test-threads=1로 별도 폐기 프로세스에서 실행했다. 모든 명령에서 타 격리 GUI 0개였다. 생성한 표·문서와 localhost 합성 제공자만 사용했다. HWP 1×3·2×1·3×1과 HWPX 가로·세로 삼등분, 제한 격자 2×3·3×2·3×3가 모두 통과했다. 직접 실행과 내부 격리 자식의 같은 결과를 중복 계산하지 않았다. 기존 보존 608개와 이번에 추가한 5개가 전후 일치했다.

| n005-direction-regression stdout | SHA-256 |
| --- | --- |
| HWP 1×3 | 7adbac4aea838348f840db999dbb53c815ae07c9bff71e88ea9106fad7967b53 |
| HWP 2×1 | c12ab1f2efe2ffb15b7776819791b269e8584b3e6bbb4ff09e6c6a027b2cce6d |
| HWP 3×1 | 40dab4367fab52d2bd05e6e368a4a0872f5b395078b0c9941b9b8da466a9a7fe |
| HWPX 가로 / 세로 삼등분 | f75480f0ebadf8f54439e5196ead04443e8b0c0c7f2b92578a960700d99693cf / 20b5bf6e45f1ec364fe5f28c1e179844ababfb77fb278098b1d148f57ed2960d |
| HWPX 2×3 / 3×2 / 3×3 | c39dc277f2fd369e0b74f4b4e8bc473e634809671bc35fef07076ce52e18e853 / 37b59d28decf11964ad3471ac6207d060851be59a420afa6cec7c7b92220cd1a / 0f47fdf9871658b3d3760d27a8cfb2addf8d807f2f8110b8055cfbc21df693ad |
| preserved-before / after.json | aac9d00a2b74a3002f0ca7583583b3e1e2e2eb66191e4143fb39b76c3d18f588 |

새 링크, 설치, 운영 프로필·실제 모델은 미실행이다.
