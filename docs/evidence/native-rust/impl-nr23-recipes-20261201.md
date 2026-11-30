# NR-23 반복 작업 recipe·명령 확장 구현 노트 (2026-12-01)

브랜치 `claude/nr23-recipes-8cd1e0`(기준 `e9481b385`). 이 세션은 구현만 했다. `cargo` 빌드·체크·시험, `scripts/Build-RhwpWrap.ps1`, Windows GUI 시험은 실행하지 않았다. 아래 시험은 합본 빌드에서 실행할 표적이다. 계약은 [구역·쪽·바탕쪽·표·개체 반복 작업 명령](../../../apps/editor-native/.dosa/macro_recipe_extension.md)에 적었다.

## 공통 구조

- 기존 `Command` 열거형에 변형 여덟 개, `ReplayError`에 변형 일곱 개, AI 계획 `Step`에 변형 여덟 개를 끝에 추가했다. 기존 변형의 이름·순서·직렬화 형식은 바꾸지 않았다.
- 기록 스키마: G088 명령은 38, N038 명령은 39. `LATEST_RECORDING_SCHEMA`를 37에서 39로 올렸다. 스키마 1~37 기록은 그대로 읽는다.
- 기록과 편집의 원자 게시: 편집 서비스의 기존 `publish_recorded_edit`(체크포인트 → 편집 → 기록 게시 → 실패 시 복원)를 새 편집 일곱 개에 연결했다. 새 파일 `domain/services/recipe_extension_edits.rs`, `host_recipe_extension.rs`, `jueony_recipe_extension.rs`에 두었다.
- 업무 메뉴: **업무 → 업무 반복 치환 정의**에 단추 **구역·쪽·표·개체 기록·실행**(제어 ID 697)을 추가했다. 기록이 없는 정의는 명령 목록 → 값 입력 → 변경 전후 확인 → 편집과 기록을 함께 게시한다. 기록이 있는 정의는 현재 대상에서 다시 검토하고 승인하면 편집만 한다.
- Agent 연결: 기존 **업무 기록 AI 요청**·**AI 재생과 기록 저장**(마스킹 AI 재생)에 새 명령 여덟 개를 단계로 추가했다. 모델에는 `{"steps":[{"command":"set_cell_fill","slot":1}]}`처럼 명령 이름과 슬롯만 보내고, 기록 값·원문은 보내지 않는다. 응답이 고정 계획과 다르거나 문서 SHA-256 지문이 바뀌면 거절한다. 반복 작업 기록 JSON 내보내기·가져오기도 같은 이름표로 지원한다.

## G088 · 구역·쪽·바탕쪽 반복 recipe 확장 — 구현 완료(검증 대기)

사용자 동작

1. 구역 쪽 테두리 표시 범위: 현재 구역의 모든 쪽·첫 쪽만·첫 쪽 제외와 머리말·꼬리말 포함 여부를 기록·재생한다. 용지가 같고 이전 값이 같은 다른 구역에는 기록 구역과 선택 구역을 함께 보여 주고 승인 뒤 적용한다(새 기록은 만들지 않는다).
2. 구역 홀수/짝수 쪽 단색 배경: 한쪽 배경만 바꾸고 반대쪽 배경은 유지한다. 재생은 용지·양쪽 배경이 기록과 같을 때만 허용한다.
3. 바탕쪽 한 줄 새로 만들기: 바탕쪽이 없는 구역에 양쪽 공통 한 줄을 만든다. 형식(HWP/HWPX)과 용지가 같고 아직 바탕쪽이 없는 구역에만 재생한다. 기존 바탕쪽 문구 치환·삭제·위치 기록과 겹치지 않는다.

바꾼 파일: `apps/editor-native/src/section_page_recipes.rs`(신규), `macro_replay.rs`, `manual_recipe_extension.rs`(신규), `manual_macro_model.rs`, `preview_recipe_extension.rs`(신규), `window_recipe_extension.rs`(신규), 편집 포트 3개 파일, `macro_store.rs`, `.dosa/macro_recipe_extension.md`(신규).

작성한 시험(합본 빌드 표적, `cargo test -p jueony-editor-native --lib section_page_recipes`)

- `macro_replay::section_page_recipes::tests::g088_page_border_recipe_records_replays_and_rolls_back` — 양형식 기록 게시 실패 원복(이력 없음), 성공 한 번 Undo, 이미 적용된 대상 거절, 별도 사본 재생·저장 재열기, 낡은 승인 거절, `stage` 사본.
- `…::g088_page_border_recipe_maps_only_to_a_reviewed_other_section` — 두 구역 문서에서 정확 재생은 다른 구역을 거절, 선택 재매핑은 기록 금지·적용 허용.
- `…::g088_parity_background_recipe_records_replays_and_rolls_back` — 홀수 쪽 변경, 짝수 쪽 보존, 원복·Undo·재열기. 엔진이 홀짝 배경을 읽지 못하는 형식은 편집 전 거절하고, 최소 한 형식에서 통과해야 한다.
- `…::g088_master_line_creation_recipe_records_replays_and_rolls_back` — 빈 문구 거절, 게시 실패 원복, 이미 바탕쪽이 있는 구역·다른 형식 거절, 사본 재생·재열기.
- `…::g088_section_recipes_publish_to_the_workspace_and_exchange_as_json`(Windows) — 실제 `MacroStore` 게시, 같은 이름 재게시 `NameInUse`의 편집 원복, JSON 내보내기·가져오기 이름표, 가져온 기록의 재생.
- `macro_replay::manual_model::recipe_extension::tests::nr23_recipe_steps_send_only_the_command_and_slot`(Windows) — 여덟 단계의 고정 직렬화와 왕복.
- 실행 파일 쪽: `preview::recipe_extension::tests::nr23_recipe_inputs_parse_only_the_documented_notation`, `…::nr23_page_border_input_requires_pages_and_keeps_unspecified_bands`.

못 끝낸 것과 이유

- 빌드·시험·실제 Windows 창 검증: 이 세션의 규칙상 실행하지 않았다(합본 빌드 대기). 특히 HWP 형식에서 홀짝 배경·바탕쪽 생성의 엔진 지원 여부는 시험이 실행돼야 확정된다. 지원하지 않는 형식은 편집 전에 거절하도록 만들었다.
- 쪽 번호 위치, 쪽 감추기, 그러데이션·PNG 배경, 구역 나누기·합치기는 이번 확장에 넣지 않았다. 기존 기록·재생 근거가 없는 명령이라 별도 범위로 남긴다.
- 한글 2024 비교: 이 항목은 기능 문서에서 한글 검증 NA다.

## N038 · 반복 작업의 표·개체 명령 확장 — 구현 완료(검증 대기)

사용자 동작

1. 표 셀 배경(`#RRGGBB`/없음), 셀 안 여백(네 값/표 기본값 상속), 셀 크기(너비·높이), 표 바깥 여백, 표 기본 안 여백을 기록·재생한다. 기록에는 셀 주소, 표 앵커 문단 원문, 셀 첫 문단 원문, 표 격자 지문(기존 `cell_geometry`)과 이전 값을 저장한다. 검토 단계에서 같은 형식 사본에 적용·저장·재열기해 값과 셀 원문이 유지되는지 확인하고, 유지되지 않는 형식은 거절한다.
2. 글상자·개체 캡션 문단 치환: 캐럿이 있는 본문 문단에 대상 개체가 하나일 때 첫 문단을 바꿔 기록한다. 재생은 같은 개체 번호·문단과 앵커 원문·이전 문구가 같을 때만 한다(라이브러리는 문단 번호를 임의로 지정할 수 있다).
3. 모든 표·개체 명령은 기록 게시 실패 시 문서 바이트·리비전·Undo 이력을 유지하고, 성공은 Undo 한 번이다. 마스킹 AI 재생과 JSON 교환을 지원한다.

바꾼 파일: `apps/editor-native/src/table_object_recipes.rs`(신규) 및 G088과 같은 공통 파일.

작성한 시험(`cargo test -p jueony-editor-native --lib table_object_recipes`)

- `macro_replay::table_object_recipes::tests::n038_cell_fill_recipe_records_replays_and_rolls_back` — 양형식 원복 바이트·이력, 한 번 Undo, 이웃 셀 원문 보존, 다른 셀 거절, 같은 값 거절, 사본 재생·재열기, `stage`.
- `…::n038_cell_padding_recipe_records_replays_and_rolls_back` — 음수 여백 거절 포함.
- `…::n038_cell_size_recipe_records_replays_and_rolls_back` — 0 너비 거절 포함.
- `…::n038_table_margin_recipes_record_replay_and_roll_back` — 바깥 여백·기본 안 여백 각각.
- `…::n038_cell_fill_recipe_publishes_to_the_workspace_and_exchanges_as_json`(Windows) — 실제 저장소 게시, `NameInUse` 원복, JSON 이름표와 가져온 기록 재생.
- `…::n038_object_text_recipe_refuses_a_missing_object_without_editing`.

공통 시험 도우미 `record_and_replay`는 형식별로 엔진·저장 사본이 값을 지키지 못하면 편집 없이 거절됐는지 확인하고, 각 명령은 최소 한 형식에서 기록돼야 통과한다.

못 끝낸 것과 이유

- 빌드·시험·Windows 실제 창 검증: 합본 빌드 대기.
- 글상자 문구는 첫 문단 기준의 업무 메뉴 입력만 제공한다. 실제 글상자·캡션이 있는 합성 양식을 이용한 기록·재생 시험은 개체 생성 fixture가 필요해 작성하지 않았다(없는 개체의 거절만 시험).
- 사각형 채움(좌표 보존 포트 미비), 셀 병합·나누기, 중첩 표, PNG 이외 그림·수식 명령은 이번 확장에 넣지 않았다.
- 셀 안 여백은 기존 AI 검토(`agent_cell_padding`)가 HWPX만 허용한다. 이번 recipe는 형식마다 저장 사본으로 판정하므로 HWP에서 값이 유지되지 않으면 거절된다.

## 통합 때 확인할 공유 파일

- `apps/editor-native/src/macro_store.rs`: `LATEST_RECORDING_SCHEMA` 37→39. 다른 세션도 새 기록 스키마(38 이상)를 추가했다면 번호를 다시 매겨야 한다. 새 번호는 `macro_replay.rs`의 `recording_schema()` 두 줄과 시험의 `38`/`39` 단언에만 있다.
- `apps/editor-native/src/macro_replay.rs`: `ReplayError`·`Command` 끝에 변형 추가, `recording_schema`·`manual_exchange_label`·`is_valid_recording`·`stage` 끝에 분기 추가, 모듈 선언 두 개.
- `apps/editor-native/src/manual_macro_model.rs`: `Step` 끝 변형, 분기 6곳에 한 줄씩, `can_save_recording` 한 줄.
- `apps/editor-native/src/macro_library_dialog.rs`: 상수 `RECIPE_EXTENSION = 697`, `MacroLibraryAction::RecipeExtension`, 단추 위치 `[145, 716, 124, 18]`, 활성화 두 줄.
- `apps/editor-native/src/window.rs`: 모듈 선언 두 줄과 `MacroLibraryAction::RecipeExtension` 분기 5줄.
- `apps/editor-native/src/preview.rs`(모듈 선언 두 줄), `model_dialog.rs`(확인 함수 한 개), `jueony.rs`·`host.rs`·`domain/services/editing.rs`(모듈 선언 각 두세 줄).
