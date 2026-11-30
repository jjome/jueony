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

## 2차 (통합 담당 2차 요청)

기준: 통합 브랜치 `claude/native-integration-20261201`을 항목마다 합친 뒤 작업했다. 커밋 `24b57c0ff`(2차 recipe·AI 단계·업무 메뉴), `4bb8061c3`(글상자·캡션 fixture 시험). 빌드·시험은 이번에도 실행하지 않았다.

공통

- 기록 스키마: G088 2차 명령은 40, N038 2차 명령은 41. `LATEST_RECORDING_SCHEMA`를 39에서 41로 올렸다. `Command`·`ReplayError`·`Step` 끝에 변형만 추가했다.
- 새 파일: `section_structure_recipes.rs`(G088 2차), `nested_object_recipes.rs`(N038 2차), `preview_recipe_round_two.rs`(업무 메뉴 입력 해석·검토). 원자 게시 편집 9개를 기존 내 파일(`recipe_extension_edits.rs`·`host_recipe_extension.rs`·`jueony_recipe_extension.rs`)에 추가했다.
- 2차 명령은 기록된 대상(문단·쪽·구역·캐럿·표)에만 재생한다. 검토 단계에서 같은 형식 사본에 적용·저장·재열기해 결과가 유지되는지 확인하고, 유지되지 않거나 엔진이 거절하는 형식은 편집 없이 거절한다. 기록 게시가 실패하면 체크포인트로 되돌린다.
- 업무 메뉴 **구역·쪽·표·개체 기록·실행**의 명령 목록이 20개로 늘었다. PNG 배경은 기존 PNG 선택 창(1 MiB 이하, 고정 로컬 드라이브)을 쓰고 기록에는 승인한 바이트(최대 512 KiB)를 넣는다. 구역 나누기·합치기는 입력 없이 변경 전후 확인만 한다.
- AI 재생: `set_page_number_position`, `set_page_hide`, `set_section_gradient`, `set_section_png_background`, `insert_section_break`, `merge_sections`, `edit_table_span`, `replace_nested_cell_text`, `replace_equation_script` 단계를 추가했다. 명령 이름과 슬롯만 보내고, 현재 캐럿 대상이 기록된 대상과 같을 때만 적용한다(`same_target`). JSON 내보내기·가져오기 이름표도 추가했다.

### G088 2차 — 구현 완료(검증 대기)

사용자 동작

1. 쪽 번호 위치: 캐럿 문단에 쪽 가운데 위/아래 번호를 두거나 옮긴다. 기록은 문단·원문·형식과 기존 위치를 저장하고, HWPX에서 처음 번호를 둘 때는 기존 `check_first_hwpx_page_number` 조건을 따른다. 다른 형식의 재생은 거절한다.
2. 현재 쪽 감추기: 머리말·꼬리말·바탕쪽·테두리·채우기·쪽 번호 감춤을 기록한다. 쪽 번호, 소유 문단과 원문, 구역 용지, 이전 감춤 값을 확인한다.
3. 구역 그러데이션 배경(모든/홀수/짝수 쪽): 두 색과 각도(0–359)를 기록하고 이전 그러데이션·용지를 확인한다.
4. 구역 첫 쪽 PNG 배경: PNG 서명·SHA-256·크기를 확인하고 이전 배경 지문과 용지가 같을 때만 재생한다.
5. 구역 나누기·앞 구역과 합치기: 엔진의 기존 승인 지문(`section_break_fingerprint`, `section_merge_fingerprint`)과 문단 원문을 저장하고, 재생 직전에 다시 비교한다. 적용 뒤 캐럿은 새 구역 첫 문단(나누기) 또는 앞 구역 첫 문단(합치기)으로 옮긴다.

작성한 시험(`cargo test -p jueony-editor-native --lib section_structure_recipes`)

- `macro_replay::section_structure_recipes::tests::g088_page_hide_recipe_records_replays_and_rolls_back`
- `…::g088_gradient_recipe_records_replays_and_rolls_back` — 전체·홀수 쪽, 360도 거절
- `…::g088_png_background_recipe_records_replays_and_rolls_back` — `picture-caption.hwpx`의 PNG, PNG 아닌 바이트 거절
- `…::g088_section_break_and_merge_recipes_record_replay_and_roll_back` — 다른 원문의 지문 거절, 나눈 사본의 합치기, 첫 구역 합치기 거절
- `…::g088_page_number_recipe_records_replays_and_rolls_back` — 다른 형식 거절
- `…::g088_structure_codes_round_trip` — 감춤·홀짝·위치 부호의 왕복
- 각 시험의 공통 도우미가 형식별로 게시 실패 원복(바이트·이력), 한 번 Undo, 스키마 40, JSON 왕복, 이미 적용된 대상 거절, 낡은 승인 거절, 별도 사본 재생·재열기, `stage` 사본을 확인한다. 엔진이 지원하지 않는 형식은 편집 없이 거절됐는지 확인하고, 명령마다 최소 한 형식에서 기록돼야 통과한다.
- 실행 파일: `preview::recipe_extension::round_two::tests::nr23_round_two_inputs_parse_only_the_documented_notation`, `macro_replay::manual_model::recipe_extension::tests::nr23_round_two_steps_run_only_on_their_recorded_target`.

못 끝낸 것과 이유

- 빌드·시험·Windows 실제 창 검증: 합본 빌드 대기. 형식별 엔진 지원(HWP의 그러데이션·PNG 배경 등)은 시험을 돌려야 확정된다.
- AI 재생으로 구역을 합치면 `apply_manual_model`의 기존 갱신 경로(`publish_page_setup`)가 캐럿을 옮기지 않는다. 업무 메뉴 실행은 캐럿을 옮기지만, AI 경로는 기존 함수 수정이 필요해 남겼다.

### N038 2차 — 부분(코드 가능한 항목 완료, 엔진 포트 2건 보류)

사용자 동작

1. 표 셀 병합·나누기: 캐럿 표에서 `병합 시작행 시작열 끝행 끝열` 또는 `나누기 행 열`(1부터)을 기록한다. 표 주소, 앵커 문단·시작 셀 원문, 표 격자 지문(`cell_geometry`)과 엔진의 `can_edit_table_span`을 확인한다. 표 셀에 캐럿이 있으면 적용 뒤 캐럿을 병합 시작 셀로 옮긴다.
2. 중첩 표 셀 문구: `찾을 문구 => 바꿀 문구`가 중첩 표 셀에서 한 곳만 일치할 때 기록한다. 셀 경로, 셀 원문 전체와 바이트 범위를 저장하고, 재생은 같은 경로·범위·원문일 때만 한다.
3. 본문 수식 스크립트: 현재 쪽에 직접 수식이 하나일 때 스크립트를 바꿔 기록한다. 쪽, 개체 주소, 앵커 원문, 형식과 원래 스크립트를 확인하고 기존 `replace_inline_equation_script`를 사용한다.
4. 글상자·캡션 문단(1차 명령)을 `object-stories.hwp/hwpx` fixture로 기록·재생하는 시험을 추가했다.

작성한 시험(`cargo test -p jueony-editor-native --lib nested_object_recipes table_object_recipes`)

- `macro_replay::nested_object_recipes::tests::n038_table_merge_and_split_recipes_record_replay_and_roll_back` — 2×3 표 병합, 병합 사본의 나누기, 역순 범위 거절
- `…::n038_nested_cell_text_recipe_records_replays_and_rolls_back` — `nested-cell-search.hwpx`, 빈 범위 거절
- `…::n038_equation_script_recipe_records_replays_and_rolls_back` — `equation-inspector.hwpx`, 다른 형식·빈 스크립트 거절
- `macro_replay::table_object_recipes::tests::n038_object_text_recipes_record_and_replay_on_caption_and_text_box_fixtures` — 캡션·글상자 각각, 다른 개체 보존, 원문이 다른 사본 거절

못 끝낸 것과 이유

- 사각형 채움: 래퍼에 채움을 바꾸는 포트가 없다. 공식 엔진의 `set_shape_properties_native`는 좌표(x/y_coords)를 다시 쓴다(기존 감사 `nr-23-n038-textbox-fill-port-audit.md`). 좌표·변환·원시 레코드를 보존하는 포트는 `engine/rhwp-wrap/src/rhwp/objects.rs`에서 upstream rhwp의 도형 직렬화 경로를 보고 만들어야 하는데, 이 worktree에는 `upstream/`이 없어 API와 직렬화 동작을 확인하거나 엔진을 빌드할 수 없다. 추측한 엔진 코드가 합본 빌드를 깨지 않도록 작성하지 않았다. 필요한 것: upstream 소스와 엔진 빌드가 있는 환경에서 `resize_body_rectangle_extents`와 같은 형태(복사한 섹션 모델 digest 대조 + `atomic_edit`)의 단색 채움 포트와 양형식 왕복 시험.
- PNG 이외 그림 명령: 래퍼의 그림 API(`body_png_picture`, `resize_inline_png`, 레이아웃의 `PagePicture.png`)가 PNG 전용이다. JPEG 등은 `rhwp/pictures.rs`의 엔진 확장이 먼저 필요해 같은 이유로 보류했다.
- 중첩 표 셀 병합·나누기: 엔진 API(`edit_nested_table_span`)는 있으나 Windows 전용 보기 상태 타입 `CellTablePath`를 기록에 담는 형식과 중첩 표 격자 지문 설계가 더 필요해 이번에는 셀 문구 명령만 했다.
- 빌드·시험·Windows 실제 창 검증: 합본 빌드 대기.

### 2차에서 바꾼 공유 파일

- `macro_store.rs`: `LATEST_RECORDING_SCHEMA` 39→41(한 줄).
- `macro_replay.rs`: 모듈 선언 두 개, `ReplayError` 6개·`Command` 9개 변형, `recording_schema`·`manual_exchange_label`·`is_valid_recording`·`stage` 분기.
- `manual_macro_model.rs`: `Step` 끝 변형 9개.
- `window.rs`·`macro_library_dialog.rs`·`model_dialog.rs`·`preview.rs`는 2차에서 바꾸지 않았다.
