# NR-21 A018 네이티브 Agent 연결 조사

고정 기준은 `7c1d2ea0f74df2ef856c329bccf68a1fe190ee7f`이다. 결론은 **연결 의존성 대기**다. 점 책갈피 엔진과 Win32 수동 편집 경로는 재사용할 수 있다. 현재 Agent 적용 포트에서 책갈피 명령을 받으면 도구 이름 검사에서 거절되며, 텍스트 교체 이름으로 바꾸면 책갈피 대신 본문을 수정하는 명령이 된다.

## 현재 경계

- `Preview::body_insertion`은 셀 및 범위 선택을 거절한다. `bookmark_navigation_owner`와 `verify_bookmark_owner`는 열린 편집기와 문서 버전을 확인한다. `Preview::add_body_bookmark`는 적용 직전에 캡처한 본문 캐럿도 비교한다. `AgentEditCapture`의 문단 SHA-256은 기존에 캡처한 텍스트를 검사하며, 그 자체로 책갈피 구조를 검증하지는 않는다.
- `engine/rhwp-wrap/src/rhwp/bookmarks.rs`의 기존 추가 명령은 한 이름, 빈 값·제어 문자 거절, 최대 100자, 동명 거절, 문단당 한 점 책갈피, 문단 안 UTF-8 경계, 지원 컨트롤 및 문서 구조를 검사한다. 기대 섹션 지문, 인접 섹션, 문서 자원을 원자적 편집에서 대조한다. 이 검사를 Agent에서 복제할 필요는 없다.
- `model_runtime::BodyToolCall` 및 네 공급자의 요청·응답은 `replace_body_text(slot, replacement)`로 고정돼 있다. `AgentToolPort::receive`는 다른 도구 이름을 거절한다. `ApprovedAgentTools`는 `ReplaceText`만 만들어 사본 검사 후 `replace_text_batch`를 호출한다. `ModelSession` 역시 보류 항목에서 `WindowAgentReview`만 보유한다. Win32의 비교 모달·확정 메시지와 ID의 일회 소비는 재사용 후보지만, 현재 타입 그대로 책갈피 결과를 적용할 수는 없다.

## 최소 후속 계약

사용자가 먼저 정한 단일 본문 캐럿을 슬롯 0으로 고정하고, 합성 도구 `add_body_bookmark`는 호출 ID, 슬롯 0, 단일 이름만 받는다. 모델에서 주소·오프셋·지문·경로를 받지 않는다. 여분 호출·필드, 이름 배열, 동명, 타깃 변경, 보호된 구조는 거절한다. 실제 승인 화면에 이름과 구역·문단·위치를 표시하고, 적용 시 편집기 소유권·리비전·캐럿·문단 지문과 기존 원본 보호를 재검증한다. 같은 형식의 새 임시 사본을 저장·재열기해 실제 이름·위치와 본문 보존을 비교한 뒤 엔진에 한 번 적용한다.

| 필요한 파일 | 후속 변경 |
| --- | --- |
| `apps/editor-native/src/agent_review.rs` 또는 별도 책갈피 검토 모듈 | 본문 교체와 구분한 책갈피 검토 및 사본 검증 |
| `apps/editor-native/src/model_session.rs`, `apps/editor-native/src/agent_edit_controller.rs` | 텍스트 교체에 고정된 보류·확정 슬롯에 별도 책갈피 타입 추가 |
| `apps/editor-native/src/preview.rs`, `apps/editor-native/src/window_agent_review.rs` | 기존 캡처·책갈피 편집·승인 모달·일회 적용 큐 연결 |
| `apps/editor-native/src/model_runtime/mod.rs`, 선택한 한 공급자 어댑터와 요청 진입점 | 실제 공급자 연결 때 별도 도구를 등록하고 호출을 엄격히 해석. 기존 재작성 스키마 유지 |

다음 검수는 합성 명령 하나를 네이티브 승인 큐로 흘려 HWP·HWPX에서 같은 형식 사본 재열기와 한 번 Undo를 확인한다. 승인 없음, 복수 이름 또는 호출, 보호 영역, 오래된 탭·리비전·캐럿에서 사본 및 원본 미변경도 확인한다.

## 확인 범위

`git grep -n -E 'REPLACE_BODY_TOOL|WindowAgentReview|body_insertion|add_body_bookmark' 7c1d2ea0 -- apps/editor-native/src engine/rhwp-wrap/src` 및 `git show 7c1d2ea0:<path>`로 위 경계를 확인했다. 두 형식의 수동 추가 및 Undo/Redo는 [NR-14 검증 기록](nr-14-a018-a020-win32-point-bookmark-editing.md)에 있으며, 이 조사에서는 실행을 반복하지 않았다. 합성 Agent 명령과 해당 사본·Undo는 연결 의존성이 충족된 뒤 검증할 범위다. 제품 코드, 공급자 스키마, 실제 사용자 프로필과 계정에는 접근 또는 변경하지 않았다.
