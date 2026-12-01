# NR-23 반복 작업 recipe·명령 확장 구현 노트 (2026-12-01)

브랜치 `claude/nr23-recipes-8cd1e0`(기준 `e9481b385`). 이 세션은 구현만 했다. `cargo` 빌드·체크·시험, `scripts/Build-RhwpWrap.ps1`, Windows GUI 시험은 실행하지 않았다. 아래 시험은 합본 빌드에서 실행할 표적이다. 계약은 [구역·쪽·바탕쪽·표·개체 반복 작업 명령](../../../apps/editor-native/.dosa/macro_recipe_extension.md)에 적었다.

## 4차 목록 (통합 담당 4차 요청, 진행 순서)

3차까지의 '남은 것' 가운데 외부 환경이 아닌 코드 항목이다. 결과는 맨 아래 '4차' 절에 적는다.

1. N038 · TIFF 그림 형식: 래퍼 머리글 크기 읽기와 삽입·크기 조절·`ResizeInlinePicture` 기록에 `tif` 추가.
2. N038 · 앱 그림 넣기 메뉴가 PNG 외에 JPEG·BMP·TIFF를 받는다(파일 선택 필터, 크기 계산, `Jueony::insert_inline_picture`).
3. N038 · 네이티브 미리보기 그림 층에 JPEG·BMP·TIFF 그림을 PNG로 바꿔 표시하고 클릭으로 고를 수 있게 한다. 엔진의 BMP·TIFF→PNG 변환 함수를 공개하는 새 엔진 패치(z 228개)와, 고른 그림의 크기 조절이 형식과 무관하게 동작하도록 앱 크기 조절 경로를 바꾼다.
4. N038 · 글상자·캡션 문구 기록의 업무 메뉴 입력에서 문단 번호를 고를 수 있게 한다(지금은 첫 문단만).
5. 이미 끝난 항목 확인: 중첩 표 셀 병합·나누기 recipe(3차 `82be8a564`), AI 재생으로 구역을 합칠 때의 캐럿(3차 `55b12ffda`), 새 명령의 AI 재생 단계(3차까지 모든 명령에 있음).
6. 코드만으로 끝낼 수 없는 것: GIF(엔진 `image` crate에 `gif` 기능이 꺼져 있어 엔진 의존성 변경이 필요), 빌드·시험·Windows 창 검증, 그림 통합 시험 실패의 추적 출력.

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

## 3차 (통합 담당 3차 요청과 그림 시험 실패 수정 요청)

항목마다 시작 전에 통합 브랜치를 합치고 항목이 끝나면 커밋했다. 빌드와 시험은 실행하지 않았다. 이 PC의 NVMe 재설정 때문에 통합 담당이 빌드를 멈췄으므로 아래 시험은 모두 작성만 했다.

### 그림 통합 시험 실패 (`tests/pictures.rs::inline_png_selection_and_resize_preserve_source_and_neighbor_text_styles`) — 원인 미확정, 추적 실행 대기

- 계약 판단: 시험의 기대가 맞다. 굵게·기울임 이웃 문단의 인라인 PNG를 다시 연 문서에서 크기 조절하고, 저장·재열기 뒤 크기와 이웃 서식이 남아야 한다. 이 계약은 통과하는 단위 시험 `resize_inline_png_preserves_the_selected_preview_in_both_formats`와 같으므로 의도된 거절이 아닌 결함으로 보고 시험은 고치지 않았다.
- 정적 분석에서 원인이 아님을 확인한 것: `load_limited_shared`(한도 포함 비교), `crop`·`crop_reference_size`, `content_inset`, 그림 밴드 재투영(떠 있는 그림만 해당), `recompose_section`, `apply_with_rollback`, 엔진 `set_picture_properties_native`의 페이지 트리 캐시 무효화(호출함).
- 의심 지점: `d65ed4cbb`("Require a visible PNG after inline picture resize")가 크기 조절 뒤 미리보기 검사(`fits_body_picture(..., Some(&png))`)를 더하면서 단위 시험 `rhwp::pictures::`만 돌렸고 통합 시험은 돌리지 않았다.
- 실패 시험과 통과 시험의 차이는 2×1 PNG, 굵게·기울임 이웃 문자열, 다시 연 문서에 넣은 그림, 래퍼 `DocumentEdit::ReplaceText`로 넣은 본문, 크기 조절 직전의 `layout`·`picture_at` 호출이다. 앞의 세 가지를 하나씩 떼어 낸 단위 시험을 추가했다.
- 커밋
  - `9e14dda4c`: 크기 조절 검사를 이름 붙은 항목(size, asset, image_dimensions, section_model, resources, other_sections, 미리보기)으로 나누고, 환경 변수 `RHWP_WRAP_TRACE_PICTURE_RESIZE`가 있을 때만 거절 항목과 달라진 문단 필드를 stderr에 쓴다.
  - `895f51fc3`: `resize_inline_png_accepts_a_wide_png_in_plain_text`, `…_accepts_an_insertion_into_a_reopened_document`, `…_accepts_bold_and_italic_neighbor_runs`.
- 요청한 실행(PowerShell): `$env:RHWP_WRAP_TRACE_PICTURE_RESIZE='1'; cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --test pictures inline_png_selection_and_resize_preserve_source_and_neighbor_text_styles -- --nocapture`와 위 세 단위 시험. 출력으로 거절 항목이 정해지면 수정한다. 정적 분석만으로 원인 하나를 고를 수 없어 후보 수정은 커밋하지 않았다.
- 주의: 3차에서 만든 JPEG·BMP 크기 조절(`picture_formats.rs::resize_inline_picture`)도 같은 모델 검사를 쓴다. 원인을 고칠 때 두 곳을 함께 고쳐야 한다.

### G088 3차 — AI 재생 구역 나누기·합치기 캐럿 — 구현 완료(검증 대기)

- `55b12ffda`: `SectionStructureChange::structure_caret_after()`가 구역 나누기 뒤에는 새 구역 첫 문단, 합치기 뒤에는 남은 앞 구역 첫 문단을 돌려준다. `ApprovedManualReplay::structure_caret()`가 이 두 단계에만 값을 주고, `preview.rs::apply_manual_model`은 이 값이 있으면 `apply_edit`으로 캐럿을 옮긴다(셀 초점은 `publish_body_edit`가 해제). 다른 AI 재생 단계는 이전처럼 갱신만 한다.
- 시험: 기존 나누기·합치기 기록 시험에 캐럿 위치 확인을 더했다.

### N038 3차 — 구현 완료(검증 대기)

1. 중첩 표 셀 병합·나누기 — `82be8a564`, 기록 스키마 42
   - `CellTablePath`는 Windows 보기 상태 타입이라 기록에는 최상위 표 주소와 경로의 소유 셀·문단·개체 번호(`StoredOwner`)를 저장하고, 재생 때 `CellTablePath::new`로 다시 만든다(깊이 8까지).
   - 중첩 표 격자 지문: 32×32 좌표마다 셀이 있는지와 첫 문단 원문을 SHA-256으로 묶는다(`nested_grid`). 엔진 `can_edit_nested_table_span`이 허용하고 지문·앵커 원문이 같을 때만 재생한다. 적용 뒤 캐럿은 바깥 표의 앵커 문단으로 옮긴다.
   - 업무 메뉴 "중첩 표 셀 병합·나누기"(`병합`·`나누기`, 중첩 표 셀 보기에서 고른 블록), AI 단계 `edit_nested_table_span`.
   - 시험: `n038_nested_table_merge_and_split_recipes_record_replay_and_roll_back`(`g132-nested-span.hwpx`, `nested-cell-search.hwpx`).
2. 사각형 채움 — `7713e3062`(엔진 패치), `137834133`(래퍼), `98a509219`(recipe), 기록 스키마 43
   - 엔진 패치 `engine/patches/` + z 233개 + `-nr23-rect-fill.patch`: `direct_rectangle_solid_fill_native`(읽기)와 `set_direct_rectangle_solid_fill_native`(쓰기). 채움 종류와 단색 붓만 바꾸고 `x_coords`·`y_coords`, 크기, `shape_attr`의 현재·원래 크기, 회전·뒤집기, `raw_rendering`은 건드리지 않는다. 무늬·그러데이션·그림·반투명 채움은 거절하고, 읽은 값(`expected`)이 현재와 다르면 거절한다. 엔진 시험 `direct_rectangle_solid_fill_keeps_vertices_and_transform`을 패치에 넣었다.
   - 패치 이름: 지시는 z 240개였지만 `engine/patches/` 아래 파일 이름이 240 + 21 = 261자가 되어 NTFS의 파일 이름 한도(255자)를 넘어 만들 수 없다(`cp`는 "File name too long", `checkout-index`는 "Invalid argument"). 그래서 z 233개로 정확히 255자에 맞췄다. 이름순으로 현재 가장 긴 z 222개 패치(`-g099-cell-footnote.patch`) 뒤에 온다. nr16-commands 세션도 255자를 넘지 않아야 하며, 두 세션이 모두 이 길이를 쓰면 접미사 이름순(`-n…` < `-nr23…` 등)으로 순서가 정해진다.
   - 래퍼 `rhwp/rectangle_fill.rs`: `Document::body_rectangle_fill`, `Document::set_body_rectangle_fill(format, owner, expected, fill)`. 편집 전에 복사한 구역 모델에 같은 채움을 써서 digest를 예측하고, 편집 뒤 현재 모델과 같은 형식 재열기 모델을 예측값·자원·다른 구역·쪽 수와 비교한다. 다르면 체크포인트로 되돌린다. `lib.rs`는 고치지 않았다.
   - recipe `SetRectangleFill`: 쪽, 개체 주소, 앵커 원문, 형식, 이전·새 채움(`None`은 채우기 없음). 기록된 쪽에 평범한 사각형이나 글상자로 그려지고 이전 채움이 같을 때만 재생한다. 업무 메뉴 "사각형·글상자 채우기"(`#RRGGBB` 또는 `없음`), 클릭으로 고른 사각형, 고르지 않았으면 현재 쪽의 사각형·글상자 하나가 대상이다. AI 단계 `set_rectangle_fill`.
   - 시험: 래퍼 `direct_rectangle_fill_changes_only_the_fill_in_both_formats`, recipe `n038_rectangle_fill_recipe_records_replays_and_rolls_back`(`basic-rectangle.hwpx`, 양형식).
3. PNG 이외 그림 — `459cd29fd`(래퍼), `338038c3e`(recipe), 기록 스키마 43
   - 엔진 패치는 필요 없다. 엔진의 `insert_picture_native`와 `set_picture_properties_native`는 형식과 무관하고, 엔진 그리기는 `image` crate의 `bmp`·`jpeg`·`png`·`tiff`만 디코딩한다(GIF 없음). PNG 제한은 래퍼에만 있었다(`validate_static_png`, `preview_picture`의 PNG 서명, `inserted_png_matches`의 확장자).
   - 래퍼: `insert_inline_png`의 본문을 `insert_inline_image(…, extension, natural_size)`로 옮겨 PNG와 같은 삽입 검사를 쓴다. 새 `rhwp/picture_formats.rs`는 JPEG(기준·확장·점진 Huffman 프레임, 무손실·산술 부호화는 거절)와 BMP(무압축·RLE·비트필드) 머리글에서 픽셀 크기를 읽고, `Document::insert_inline_picture`, `body_picture_image`, `resize_inline_picture`를 더한다. PNG 크기 조절은 기존 `resize_inline_png`로 넘기고, JPEG·BMP는 그림 상자와 내장 바이트 digest를 확인한다. 공개 형식 `PictureImageFormat`, `BodyPictureImage`는 `lib.rs`의 `BodyPngPicture` 바로 뒤에 더했다. 시험 fixture `engine/rhwp-wrap/tests/fixtures/two-by-one.jpg`(2×1 기준 JPEG, Windows `System.Drawing`으로 생성).
   - recipe `ResizeInlinePicture`: 앵커 문단과 원문, 개체 번호, 저장 확장자(`png`·`jpg`·`bmp`), 내장 바이트 digest, 이전·새 크기. 같은 그림·형식·바이트·크기일 때만 재생한다. 업무 메뉴 "문단 그림 크기 (PNG·JPEG·BMP)"(`너비 높이` HWPUNIT, 캐럿 문단의 그림 하나), AI 단계 `resize_inline_picture`.
   - 시험: 래퍼 `picture_headers_measure_jpeg_and_bmp_and_refuse_other_bytes`, `jpeg_and_bmp_inline_pictures_insert_resize_and_reopen_in_both_formats`, recipe `n038_inline_jpeg_and_bmp_resize_recipes_record_replay_and_roll_back`.
   - 남은 것: 앱의 그림 삽입 메뉴는 여전히 PNG 파일만 받는다(래퍼 `insert_inline_picture`는 준비됨). 네이티브 미리보기의 그림 층은 `PagePicture.png`만 그리므로 JPEG·BMP 그림의 화면 표시와 클릭 선택은 확인하지 않았다. GIF·TIFF는 넣지 않았다.

### 3차에서 바꾼 공유 파일

- `engine/patches/` + z 233개 + `-nr23-rect-fill.patch`(새 파일).
- `engine/rhwp-wrap/src/rhwp.rs`: `mod rectangle_fill;` 한 줄. `engine/rhwp-wrap/src/lib.rs`: `PictureImageFormat`, `BodyPictureImage` 정의를 `BodyPngPicture` 뒤에 추가.
- `engine/rhwp-wrap/src/rhwp/pictures.rs`: `mod formats;`, `insert_inline_png` → `insert_inline_image` 위임, `inserted_png_matches` → `inserted_asset_matches`, 크기 조절 추적 함수와 단위 시험.
- `macro_store.rs`: `LATEST_RECORDING_SCHEMA` 41→42→43. 다른 세션의 새 명령은 44 이상을 쓴다.
- `macro_replay.rs`: `Command` 끝 변형 `EditNestedTableSpan`, `SetRectangleFill`, `ResizeInlinePicture`와 `recording_schema`·`is_valid_recording`·`stage` 분기, `use` 한 줄.
- `manual_macro_model.rs`: `Step` 끝 변형 3개. `preview.rs`: `apply_manual_model`의 구조 캐럿 블록.
- 나머지는 이 세션의 파일이다(`nested_object_recipes.rs`, `section_structure_recipes.rs`, `manual_recipe_extension.rs`, `preview_recipe_extension.rs`, `preview_recipe_round_two.rs`, `recipe_extension_edits.rs`, `host_recipe_extension.rs`, `jueony_recipe_extension.rs`). `window.rs`, `macro_library_dialog.rs`, `macro_dialog.rs`는 3차에서 바꾸지 않았다.

## 4차 (통합 담당 4차 요청)

맨 앞의 '4차 목록' 순서로 진행했다. 항목마다 통합 브랜치를 합친 뒤 작업하고 커밋했다. 빌드·시험은 실행하지 않았다(아래 시험은 작성만 했다).

1. TIFF 그림 형식 — `6ebdc0e76`, 구현 완료(검증 대기)
   - 래퍼 `picture_formats.rs::tiff_size`: 첫 이미지 디렉터리의 너비(256)·길이(257) 태그를 SHORT 또는 LONG 한 값으로 읽는다(리틀·빅 엔디언). `PictureImageFormat::Tiff`(`lib.rs`), 저장 확장자 `tif`, `tif`·`tiff` 인식.
   - 앱: `ResizeInlinePicture` 기록의 허용 확장자에 `tif`, 업무 메뉴 이름 "문단 그림 크기 (PNG·JPEG·BMP·TIFF)". 기록 스키마는 그대로 43.
   - 시험: fixture `engine/rhwp-wrap/tests/fixtures/two-by-one.tif`(2×1 LZW, Windows `System.Drawing`으로 생성). 래퍼 `picture_headers_measure_jpeg_and_bmp_and_refuse_other_bytes`에 TIFF(리틀·빅 엔디언, 잘린 디렉터리 거절) 추가, `jpeg_bmp_and_tiff_inline_pictures_insert_resize_and_reopen_in_both_formats`, recipe `n038_inline_jpeg_and_bmp_resize_recipes_record_replay_and_roll_back`에 TIFF 추가.
2. 앱 그림 넣기 메뉴의 JPEG·BMP·TIFF — `71dde067a`, 구현 완료(검증 대기)
   - `image_file_dialog.rs::open_picture`: 그림 필터(`*.png;*.jpg;*.jpeg;*.bmp;*.tif;*.tiff`)와 확장자 검사, 로컬 드라이브 검사는 PNG 선택과 같다. PNG 전용 선택(`open_png`, 쪽 배경 PNG 등)은 그대로다.
   - `window_insert_commands.rs::insert_png`가 새 선택 창을 쓴다. PNG는 기존 머리글 크기 계산(`inline_dimensions`)을 그대로 쓰고, 다른 형식은 `picture_input::picture_dimensions`가 `Jueony::inline_picture_pixels`(래퍼 `PictureImageFormat::measure`)로 픽셀 크기를 읽는다. 알림 문구를 "그림"으로 바꿨다.
   - `preview.rs::insert_picture`가 `Jueony::insert_inline_picture`를 부른다. PNG는 래퍼에서 기존 `insert_inline_png`와 같은 검사(`insert_inline_image(…, "png", validate_static_png)`)를 거치므로 동작이 같다. 붙여넣기(클립보드 PNG) 경로는 바꾸지 않았다.
   - 시험: `image_file_dialog::tests::validates_local_absolute_paths_and_picture_extensions`. 기존 `window.rs`의 `verify_picture_input`(PNG 넣기·Undo·Redo)이 바뀐 경로를 지난다.
3. 네이티브 미리보기의 JPEG·BMP·TIFF 표시와 선택 — `db67b3cbd`, 구현 완료(검증 대기)
   - 새 엔진 패치 `engine/patches/` + z 228개 + `-nr23-image-png.patch`(파일 이름 249자): 엔진 `renderer/image_resolver.rs`의 `bmp_bytes_to_png_bytes`, `tiff_bytes_to_png_bytes`를 `pub(crate)`에서 `pub`으로만 바꾼다. JPEG 변환 `cmyk_jpeg_bytes_to_png_bytes`는 이미 `pub`이고 모든 JPEG을 RGB PNG로 바꾼다. 패치는 LF, 추가 줄에 줄 끝 공백 없음.
   - 래퍼 `preview_picture`: PNG가 아니면 `picture_formats::preview_png`가 엔진 변환 PNG를 만들고, 변환 결과의 IHDR 크기가 원본 머리글 크기와 같을 때만 그림 층(`PagePicture.png`)에 넣는다. 쪽 그림 바이트 한도는 원본과 변환 크기 중 큰 값으로 뺀다.
   - 앱 어댑터 `inline_png_size`·`resize_inline_png`: PNG는 기존 `body_png_picture`·`resize_inline_png`를 그대로 쓰고, PNG가 아닐 때(`InvalidPng`)만 `body_picture_image`·`resize_inline_picture`로 넘어간다. 그래서 미리보기에서 고른 JPEG·BMP·TIFF 그림도 기존 크기 조절 명령이 동작한다. 잘라내기·복제·문서 비교처럼 PNG 바이트(`inline_png_for_cut`)가 필요한 기능은 지금처럼 거절한다.
   - 시험: `jpeg_bmp_and_tiff_inline_pictures_insert_resize_and_reopen_in_both_formats`에 그림 층 확인(주소·글자처럼 취급·변환 PNG 2×1) 추가.
   - 영향 확인: 저장소의 HWP·HWPX fixture 중 JPEG·BMP·TIFF·GIF를 담은 것은 없어, 기존 그림 층 시험의 기대값은 바뀌지 않는다.
4. 글상자·캡션 문구 기록의 문단 선택 — `f2280340e`, 구현 완료(검증 대기)
   - 업무 메뉴 입력이 `문단 N: 문구`(1부터, 64까지)이면 그 문단을, 그 밖의 입력은 첫 문단을 바꾼다. 기록 형식(`ReplaceObjectText`, 스키마 39)은 원래 문단 번호를 저장하므로 바뀌지 않았다. 메뉴 이름을 "글상자 문단", "개체 캡션 문단"으로 바꿨다.
   - 시험: `preview::recipe_extension::tests::nr23_object_text_input_chooses_a_paragraph_only_with_the_documented_prefix`.
5. 이미 끝난 항목: 중첩 표 셀 병합·나누기 recipe(3차 `82be8a564`, 스키마 42), AI 재생 구역 합치기 캐럿(3차 `55b12ffda`). 모든 NR-23 명령(스키마 38–43)에 마스킹 AI 재생 단계가 있다.
6. 코드만으로 끝낼 수 없는 것
   - GIF: 엔진 `Cargo.toml`의 `image` 기능이 `bmp`, `jpeg`, `png`, `tiff`뿐이라 GIF를 그릴 수 없다. 엔진 의존성 기능을 바꾸는 결정과 빌드가 필요해 넣지 않았다.
   - 빌드·시험·Windows 실제 창 검증(특히 새 그림 선택 창과 미리보기의 JPEG·BMP·TIFF 표시): 외부 환경 필요.
   - 그림 통합 시험 `inline_png_selection_and_resize_preserve_source_and_neighbor_text_styles`: 추적 출력 대기. 원인을 고칠 때 `picture_formats.rs::resize_inline_picture`도 같이 고쳐야 한다.
   - 통합 실행(`97759b045`) 결과 세 요인 시험 가운데 `resize_inline_png_accepts_a_wide_png_in_plain_text`만 HWP에서 `UpdateFailed`로 실패했다. 다시 연 문서·굵게/기울임 이웃 요인은 통과했으므로 원인은 HWP로 저장·재열기한 2×1 PNG다. 정적 분석으로 확인한 것: 크기 조절은 `common`·`current` 크기만 바꾸고 자르기(`crop`)·`img_dim`·테두리 좌표는 그대로 두며, 1×1과 2×1의 그림 상자 크기는 같다(1800×1200 → 2250×1500). HWP 직렬화는 `img_dim`을 원본 크기 자리에 그대로 쓴다. 여기까지로는 원인 하나를 고를 수 없다.
   - 원인(통합 추적 실행으로 확정): 크기 조절 뒤 미리보기 확인(`d65ed4cbb`의 `check_picture_box`)이 그림을 원본 PNG의 정확한 길이(2×1 PNG는 72바이트)를 상한으로 다시 읽었다. 엔진의 HWP 자원 읽기(`parser/mod.rs`의 `resolve_limited` → `cfb_reader::read_bin_data_limited`)는 이 상한을 압축을 풀기 전의 저장 스트림 길이에 적용한다. 압축이 거의 안 되는 작은 PNG는 압축 스트림이 원본보다 길어 "BinData 'BIN0001.png' bounded 로드 실패: 스트림이 72 바이트 상한을 초과했습니다"로 실패했고, 미리보기 확인이 거짓이 되어 `UpdateFailed`가 났다. 1×1 PNG는 압축 스트림이 상한을 넘지 않아 통과했다. HWPX 읽기(`parser/hwpx/reader.rs`)는 상한을 압축을 푼 항목 크기에 적용하므로 이 문제가 없다. 추적 줄이 하나도 나오지 않은 것은 이 거절이 그림 상자 검사 안에서 `?`로 빠져나갔기 때문이다(`f855b7b10`에서 고침).
   - 수정 `4fa682c81`: 크기 조절 뒤 미리보기 확인과 추적이 상한을 PNG 최대 크기(`MAX_PNG_BYTES`, 원본을 읽을 때와 같은 값)로 두고, 읽은 바이트가 원본 PNG와 같은지는 그대로 비교한다. 다시 돌릴 시험: 래퍼 `--test pictures inline_png_selection_and_resize_preserve_source_and_neighbor_text_styles`, 단위 `rhwp::pictures::tests::resize_inline_png_`(네 개).
   - `f855b7b10`: 그림 상자 검사 안에서 실패해 `?`로 빠져나가던 거절도 추적하도록 바꾸고(이전 추적은 이 경우 아무것도 쓰지 않았다), 미리보기 검사가 실패하면 그림의 모델 값(`common`·`current`·`original` 크기, 자르기, `img_dim`, 안쪽 여백)과 쪽별 렌더 노드 값(상자·그리기 상자·자르기·기준 크기·채움·변환·효과·본문 클립)과 미리보기 결과를 쓴다. 추적 실행은 이 커밋을 합친 뒤에 해야 한다.

### 4차에서 바꾼 공유 파일

- 엔진 패치 새 파일 `engine/patches/zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz-nr23-image-png.patch`.
- 래퍼: `lib.rs`(`PictureImageFormat::Tiff` 한 줄), `rhwp/pictures.rs`(`preview_picture`의 PNG 판정 블록).
- 앱: `image_file_dialog.rs`(그림 필터·`open_picture`·확장자 검사 분리, 오류 변형 `UnsupportedPictureExtension`), `picture_input.rs`(`pixel_dimensions` 분리, `picture_dimensions` 추가), `window_insert_commands.rs`(선택 창·크기 계산·알림 문구), `preview.rs`(`insert_picture` 한 줄), `adapters/rhwp_wrap.rs`(`inline_png_size`·`resize_inline_png`), `preview_recipe_extension.rs`(이 세션 파일).
- `window.rs`, `macro_replay.rs`, `macro_store.rs`, `manual_macro_model.rs`는 4차에서 바꾸지 않았다. 기록 스키마는 43 그대로다.

### 4차 추가 — 편집기 시험 실패 5건 (통합 `cb8644793`)

다섯 시험이 모두 "기록할 수 있는 형식이 하나도 없다"로 실패했다. 같은 시험 도우미를 쓰는 다른 명령(셀 배경·크기, 중첩 셀 문구, 그러데이션 등)은 통과했으므로 도우미가 아니라 명령마다 원인이 달랐다. 정적 분석으로 찾은 원인과 고친 것(`c16142aa0`):

- 표 셀 병합(`n038_table_merge_and_split_recipes_record_replay_and_roll_back`): 기록 검토가 병합 결과를 표 격자 지문(`cell_geometry`)으로 다시 읽는데, 래퍼는 병합 셀을 `page.table_cells`가 아니라 `page.merged_cells`에 넣는다. 병합 뒤 시작 셀을 찾지 못해(`MissingCellGeometry`) 두 형식 모두 거절됐다. 나누기는 처음부터 병합 셀이라 같은 이유로 막힌다. 표 병합·나누기 명령은 병합 셀까지 포함하고 병합 여부를 표시하는 지문(`span_geometry`)을 기록·재생·검토에 쓴다. 이 명령의 기록 지문 값이 바뀌지만 스키마 41 기록은 아직 배포되지 않았다.
- 본문 수식(`n038_equation_script_recipe_records_replays_and_rolls_back`): 시험이 새 스크립트를 `"{원래} + 1"`로 만들었는데, 래퍼의 수식 바꾸기는 기존 상자 크기를 유지하며 새 스크립트의 고유 크기가 상자보다 크면 거절한다(`sqrt {3}` 상자 너비 1750 HU). 시험은 숫자 하나를 같은 너비의 숫자로 바꾼다(`3`↔`2`). 제품 코드의 계약은 그대로다.
- 쪽 감추기(`g088_page_hide_recipe_records_replays_and_rolls_back`): 래퍼는 HWPX 문서의 안쪽 쪽(첫 쪽·마지막 쪽이 아닌 쪽)만 감출 수 있는데, 시험 시료가 한 쪽짜리였다. 시험은 쪽 나누기 두 번으로 만든 세 쪽 문서의 1쪽(둘째 쪽)을 쓴다. HWP는 여전히 거절된다.
- 구역 PNG 배경(`g088_png_background_recipe_records_replays_and_rolls_back`): 래퍼는 8비트 RGB(색 형식 2) PNG만 받는데, 시험이 쓴 `picture-caption.hwpx`의 그림은 1×1 회색조(색 형식 0)였다. 시험 fixture `apps/editor-native/tests/fixtures/rgb-4x3.png`(4×3 RGB, Windows `System.Drawing`으로 생성)를 쓴다.
- 캡션 문단(`n038_object_text_recipes_record_and_replay_on_caption_and_text_box_fixtures`): 코드만으로 원인을 고르지 못했다. 시료에서 캡션 문단을 찾지 못한 경우와 검토가 거절된 경우를 구분해 실패 메시지에 적게 했다. 캡션이 먼저 실패해 글상자 경우는 실행되지 않았으므로 글상자도 다음 실행에서 확인해야 한다.
- 진단: 세 모듈의 시험 도우미가 검토 거절의 `ReplayError` 값과 요청을 모아 "최소 한 형식" 실패 메시지(`refused: …`)에 붙이고 stderr에도 쓴다.
- Win32 매크로 시험 `preview::tests::nr23_win32_cell_modal_cancel_approve_and_single_undo`(하위 프로세스, 종료 코드 101): 하위 출력이 길어 로그에서 잘렸다. `5e5e287fd`에서 상위 실패 메시지가 하위 프로세스의 `panicked at` 줄부터 16줄을 먼저, 이어서 stderr·stdout 끝 40줄씩을 보이게 했다. 이 시험은 업무 반복 치환 목록의 셀·구역·배경·양식 복사 명령(619–622 등)과 확인 대화상자를 쓰며, 이 세션이 바꾼 기능(그림, 사각형 채움, 새 recipe, AI 재생 캐럿, 단추 697)을 지나지 않는다. 코드에서 원인을 찾지 못했으므로 다음 실행의 하위 panic 줄로 판단한다.
- `tests/manual_rectangle_size.rs::n038_rectangle_two_axes_record_and_replay_hwp_hwpx`(35행 `ChangedDefinition`): 스키마 43과는 관계가 없다. 11-29의 `5101efab7`부터 `MacroDefinition`이 정의 파일의 식별자·digest(`SnapshotStamp`)를 함께 들고, 기록 게시(`save_reviewed_recording`)는 현재 목록에 같은 값이 있어야 받는다. 11-26에 작성된 이 시험은 "한 축"을 저장해 받은 손잡이를 "두 축"을 저장한 뒤에 썼으므로 손잡이가 낡아 거절됐다. `0217ef409`에서 두 정의를 저장한 뒤 목록에서 손잡이를 다시 받는다. 기록 저장은 정의 파일을 바꾸지 않으므로 두 손잡이는 끝까지 유효하다. 같은 형태를 다른 시험에서 찾았으나 `r11_cell_publication`은 다른 업무에 저장하고 `r11_macro_rename`은 거절을 기대하므로 고칠 것이 없다.

### 4차 추가 — 편집기 시험 실패 3건 (통합 `08d01b63b`)

- 표 셀 병합(`fbff370a6`): 거절 이유는 `Recipe(Document(Unsupported))`였다. `span_geometry`가 시작 셀의 쪽을 셀 캐럿(`cell_caret_rect`)으로 찾았는데, 래퍼의 셀 캐럿은 보통 셀(`ordinary_cell_paragraph`, 병합되지 않은 셀)에만 있다. 병합 뒤 다시 읽기와 나누기 전 기록에서 시작 셀이 병합 셀이라 `Unsupported`가 났다. 이제 쪽 배치를 앞에서부터(최대 64쪽) 읽어 표의 보통 셀·병합 셀 영역에서 시작 셀이 있는 첫 쪽을 찾는다. 시작 셀 원문은 `cell_paragraph`(병합 주 셀도 읽음)로 그대로 읽는다.
- 캡션 문단(`b83b50996`): `object-stories`의 표 캡션 첫 문단은 "표 "와 자동 번호 컨트롤이고, 래퍼(`replace_object_story_text`)는 컨트롤이 있는 이야기 문단의 문자열 교체를 거절한다. 시험은 비어 있지 않은 첫 문단(0)을 골랐다. 시료가 적어 둔 "가😀다" 문단(캡션 1, 글상자 0)을 고르게 했다. 업무 메뉴에서는 4차의 `문단 N: 문구` 입력으로 둘째 문단을 고를 수 있다.
- 승인 시험 `macro_recipe::tests::an_approval_cannot_cross_host_document_or_revision_and_checks_the_exact_context`(`07a7b903a`): 11-27 `9711cdf4c`부터 문서 ID는 프로세스 전체 계수기에서 나와 편집기 호스트끼리 겹치지 않는다. 11-26 이전에 쓴 이 시험은 다른 호스트에서 같은 바이트를 열면 `DocumentVersion`이 같다고 단언했다. 사본을 더 여는 경로는 없다. 시험은 이제 문서 ID가 다르고 리비전이 같음을 확인하고, 다른 호스트 승인이 `StaleDocument`로 거절되는지는 그대로 본다.
- Win32 셀 대화상자 시험(`preview.rs` 8579행, 하위 panic): 구역이 하나인 문서에서 기록된 구역 단색 배경을 구역 1에 미리 보면 `ChangedSectionBackground`여야 한다는 11-24(`3be70ba02`) 단언이다. 11-29 `e7d9780ae`가 `preview_recorded_background`를 고르게 한 구역을 먼저 읽도록 바꾼 뒤, 없는 구역은 기록 구역 비교 전에 `Recipe(...)` 오류로 끝났다. G088 recipe와는 관계가 없다. `59520d3f7`에서 기록 구역과 다른 구역이면 읽기 전에 `ChangedSectionBackground`로 거절한다. 같은 구역의 동작과 AI 재생 경로(`manual_macro_model.rs`의 호출 넷)는 그대로다.
- R11 이름 변경 시험 두 건(`tests/r11_macro_rename.rs` 38·142행): 이 세션의 `macro_store.rs` 변경은 `LATEST_RECORDING_SCHEMA` 한 줄뿐이다. 11-29 `380f2b3ed`가 일반 기록이 있는 정의의 이름 변경을 허용하고(기록은 `recording_key`로 원래 저장 키를 유지), 두 줄 기록 이름 검사를 빼고 이를 `window_form_copy_test`(두 줄 기록 "원래"·"바뀐 이름"이 있어도 이름 변경 성공)로 검증했다. 11-28에 쓴 두 시험의 단언이 이 계약과 어긋났으므로 제품은 그대로 두고 단언을 고쳤다(`663680518`): 기록 있는 정의는 이름이 바뀌고 새 이름으로 같은 기록을 읽으며, 일반 기록 이름으로는 여전히 바꿀 수 없고(거절 시 세 파일 그대로), 두 줄 기록 이름과 겹쳐도 바뀌며 두 줄 기록 파일은 그대로다.
- 표 셀 나누기(라운드 16): 병합은 기록되고 나누기만 `Recipe(Document(InvalidRange))`로 거절됐다. 나누기 기록은 시작 셀 원문을 `cell_paragraph`로 읽는데, 래퍼의 `resolve_cell_paragraph`는 `unmerged_cell`만 찾으므로 병합된 (0, 0)에서 읽기 오류가 나고 어댑터가 이를 `InvalidRange`로 바꾼다(앞서 `fbff370a6` 설명의 "병합 주 셀도 읽음"은 틀렸다). `4e6fd870a`에서 보통 셀로 읽지 못하면 `merged_primary_paragraph`(가로 병합 주 셀의 문단)로 읽는다.

## 교차 검토 (2026-12-02, nr23-forms 시험)

`0d1c87e2d` 통합본을 합친 뒤, 세션 nr23-forms가 12-01 밤에 더한 시험을 지금 제품 코드와 대조해 읽었다. 빌드와 실행은 하지 않았다. 확인한 항목은 없는 메서드와 서명, 오류 종류, 고정 데이터가 주장한 배치를 담을 수 있는지, 다른 편집기 사이의 `DocumentVersion` 비교, 값을 붙잡는 Win32 클로저, 감시기 유무, 기능 게이트다.

| 시험 | 판정 |
| --- | --- |
| `tests/a001_new_document.rs` 3개, `host::a001_tests::a001_failed_new_document_preparation_registers_no_host_session` | 통과 예상. 1 단위 용지 너비는 `valid_geometry`에서, `u16::MAX` 글꼴은 `initialize_blank_fonts`에서 거절되어 어댑터가 둘 다 `InvalidRange`로 바꾼다. `register`는 준비가 실패하면 문서를 등록하지 않는다. 가로 방향 쪽 크기 단언은 `g129_word_pdf_hwpx_copy`와 같은 규약이다. |
| `tests/a031_new_table.rs` 3개 | 통과 예상. 빈 문단에 넣은 표는 그 문단에 앵커된다(`prepare_body`의 `replaces_empty`). `WouldChangeLayout`은 표가 한 쪽 본문보다 클 때만 난다. `TableAddress`는 문단과 컨트롤 번호뿐이라 다른 편집기와 비교해도 된다. 이모지 가운데 바이트 범위(4..7)는 거절된다. |
| `business_template::tests::n040_*` 3개(`41729ebcf`) | 통과 예상. 확인하지 못한 위험이 하나 있다. 셀 전체가 표식 하나(`{{기안자}}`)인 결재란 셀을 채우는 경로는 처음 시험된다. 그런데 표 범위 미리보기는 글자 모양 ID를 비교한다. 엔진이 셀 글을 모두 지웠다가 새로 넣은 뒤에도 모양 묶음을 유지해야 통과한다. |
| `tests/g089_agent_basic_draft.rs` 4개, `window_basic_draft_agent::tests::g089_agent_review_lists_each_inserted_paragraph_as_a_structure_unit`, `window_basic_draft_agent_window_test::g089_agent_window_fills_declines_approves_and_undoes_a_basic_letter_in_both_formats` | 통과 예상. 창 시험의 데스크톱 클로저는 아무 값도 붙잡지 않고 `ModalWatchdog`을 쓴다. 메뉴 2310은 메뉴에 설치되어 분기까지 이어진다. loopback 포트는 `take_openai_edit_test_port`가 받는다. 게이트는 `native-isolated-desktop-tests`와 `model-loopback-tests`, 그리고 `--ignored`다. |

시험 16개를 읽었고 고친 시험은 없다. 제품 결함으로 의심되는 것이 하나 있다(제품 코드는 고치지 않았다).

- `window_basic_draft_agent.rs` 69·74·202행: 거절 경로 세 곳이 `self.preview.borrow()`를 쥔 채 `set_notice`를 부른다. 69행과 202행은 `match` 조건식의 임시값이 갈래 끝까지 살아 있고, 74행은 같은 블록의 `preview` 바인딩이 살아 있다. `set_notice`는 `try_borrow_mut`이 실패하면 아무것도 하지 않는다(`window.rs` 1273행). 그래서 "빈 본문 문단의 처음에 캐럿을 놓으세요" 같은 거절 안내가 조용히 사라지고, 사용자는 아무 표시도 보지 못한다. 고치는 방법은 결과를 먼저 변수에 묶은 뒤 `match`하고, 블록을 닫은 다음 안내하는 것이다. 이 경로를 지나는 시험은 아직 없다.

## 교차 검토 2 (2026-12-02, nr11-style-defs)

`8d35ffcbf` 통합본을 합친 뒤, nr11-style-defs가 12-02 0시 뒤에 낸 커밋(통합 병합 `194b98e31`·`f94d182f3`·`1f0bcb45f`로 들어온 것)과 G120 감시기 커밋 `848ecea27`을 합친 코드와 대조해 읽었다. 빌드와 실행은 하지 않았다.

| 대상 | 판정 |
| --- | --- |
| A008 `57920ec5a`, 엔진 시험 `a008_resending_the_current_next_style_is_no_change_on_locked_or_raw_styles` | 맞다. 지금 연결과 같은 다음 스타일은 잠금·원본 레코드 검사 전에 `Ok(false)`로 돌아가고, 기본 스타일(0)은 여전히 거절된다. 시험이 쓰는 이름(`EngineDocument::create`·`open`, `core.document_mut`, `record_digest`, `serialize_style`)은 모두 있고, let chain은 없다. |
| A012·A014·A015 `9c0911755`, `tests/nr11_list_id_validation.rs`의 a012·a014·a015 | 맞다. 번호·글머리 ID를 문단 목록보다 먼저 검사하므로 잘못된 ID는 `InvalidRange`, 다른 종류의 유효한 ID는 `Unsupported`다. 같은 목록을 다시 보내면 `record_optional_change`가 같은 버전을 돌려주므로 `Ok(opened)`가 맞다. |
| A011 `aab7c095a`, 같은 파일의 a011과 바뀐 두 시험(`window_tabs_test`의 개요 시험, `nr11_style_list_acceptance`) | 맞다. 목록 문단은 구역 개요 정의를 수준 없음으로 읽는다. 정의 ID는 엔진 패치의 `agent_outline_token`과 같은 `outline_numbering_id`에서 오므로 `definition_id` 비교가 성립한다. 수준을 설정하거나 지우는 요청은 `paragraph_outline_state`가 계속 거절한다. 개요 검토는 목록 문단을 `OutsideScope`로 거절한다. |
| 갤러리 `1d81561ee` | 맞다. 원래 튜플은 `review`를 옮긴 뒤 `review.added.len()`을 읽어 E0382였다. `BuiltReviewText`는 문자열을 소유하므로 개수를 먼저 묶으면 된다. |
| G120 `848ecea27` | 맞다. 시험 모듈이 `native-isolated-desktop-tests`로 묶여 있어 `ModalWatchdog`이 있고, `String::new`는 `fn() -> String`이다. |
| `window_agent_nr11_window_test.rs`의 A016·A017·N012 창 시험 | 통과 예상. 메뉴 1686(항목 10·12·14)과 2133이 설치되어 분기까지 이어진다. 맞춰 보는 문구는 제품과 바이트까지 같다. 데스크톱 클로저는 아무 값도 붙잡지 않고 창마다 감시기를 켠다. 실행 취소 뒤의 버전은 단언하지 않는다. |

시험 11개와 변경 5개(제품 수정 4개, 감시기 1개)를 읽었다. 고친 시험은 없고, 제품 결함으로 의심되는 것도 없다.

실행해 봐야 알 수 있는 위험이 셋 있다.
- A017: HWP에서 탭 적용이 실제로 받아들여지는지. NR-26 batch 84에서는 섞인 고정 데이터로 거절됐다.
- A016: 배경과 테두리를 지운 뒤 다른 장식이 HWP·HWPX를 저장하고 다시 열어도 남는지.
- N012: 소유 글자 스타일이 저장하고 다시 연 뒤에도 소유로 남는지. 남지 않으면 한 줄 대화상자가 열리지 않아, 시험은 답을 받지 못했다는 메시지로 실패한다.
