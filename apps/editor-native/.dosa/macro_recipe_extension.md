# 구역·쪽·바탕쪽·표·개체 반복 작업 명령

이 문서는 `section_page_recipes.rs`(G088)와 `table_object_recipes.rs`(N038)에 대응한다. 기존 반복 작업 기록(`DocumentMacro`)에 명령 여덟 개를 더했다. 기존 명령과 기록 스키마 1~37은 그대로 읽고 재생한다. [구역 명령](../src/section_page_recipes.rs) · [표·개체 명령](../src/table_object_recipes.rs) · [업무 메뉴 연결](../src/preview_recipe_extension.rs) · [AI 재생 단계](../src/manual_recipe_extension.rs) · [반복 작업 요구사항](../../../docs/features/04-macros-and-business.md#g088)

## 자기 계약

| 명령(기록 스키마) | 기록하는 대상과 기준값 | 재생 조건 |
| --- | --- | --- |
| `SetSectionPageBorder`(38) | 구역 번호, 구역 용지, 쪽 테두리 표시 범위(모든 쪽·첫 쪽만·첫 쪽 제외)와 양쪽·홀수·짝수의 머리말·꼬리말 포함 여부 전후 값 | 같은 구역 또는 사용자가 확인한 다른 구역의 용지와 현재 값이 기록과 같을 때 |
| `SetSectionParityBackground`(38) | 구역, 홀수 또는 짝수, 용지, 반대쪽 배경, 전후 단색 | 용지와 양쪽 배경이 모두 기록과 같을 때. 반대쪽 배경은 바꾸지 않는다 |
| `CreateMasterLine`(38) | 바탕쪽이 없는 구역, 파일 형식, 용지, 새 한 줄 | 같은 구역·형식·용지이고 바탕쪽이 아직 없을 때 |
| `SetCellFill`(39) | 셀 주소, 표 앵커 문단, 셀 첫 문단, 표 격자 지문, 전후 배경 | 주소·원문·격자·이전 배경이 모두 같을 때 |
| `SetCellPadding`(39) | 위와 같은 셀 근거, 표 기본 안 여백, 전후 셀 안 여백 또는 기본값 상속 | 위와 같고 표 기본 안 여백도 같을 때 |
| `SetCellSize`(39) | 셀 근거, 전후 너비·높이 | 셀 근거와 이전 크기가 같을 때 |
| `SetTableMargins`(39) | 셀 근거, 바깥 여백 또는 기본 안 여백 선택, 전후 네 값 | 셀 근거와 이전 값이 같을 때 |
| `ReplaceObjectText`(39) | 앵커 문단과 그 원문, 개체 번호, 글상자 또는 캡션, 문단 번호, 전후 문구 | 같은 개체의 같은 문단과 앵커 원문이 같을 때 |

모든 명령은 변수가 없는 단일 명령 기록이다. 검토(`preview`)는 문서를 바꾸지 않는다. 표·개체 명령은 현재 문서를 같은 형식의 사본에 저장·재열기한 뒤 값이 유지되는지 미리 확인하고, 유지되지 않는 형식은 거절한다. 승인(`approve`) 뒤 적용할 때는 같은 편집기·문서·리비전과 연결 원본을 다시 확인하고 기준값을 다시 읽는다.

기록(`record`)은 편집 엔진의 체크포인트를 잡고 편집한 뒤, 리비전과 Undo 이력을 확정하기 전에 업무 기록을 게시한다. 게시가 실패하면 체크포인트로 되돌리고 리비전·이력·문서 바이트를 유지한다. 성공한 편집은 Undo 한 번으로 되돌린다. 다른 구역으로 옮긴 재생은 새 기록을 만들지 않는다.

## 사용 계약

1. **업무 → 업무 반복 치환 정의 → 구역·쪽·표·개체 기록·실행**에서 정의를 고른다.
2. 정의에 업무 기록이 없으면 명령 목록에서 하나를 고르고 값을 입력한다. 색은 `#RRGGBB` 또는 `없음`, 여백은 `왼쪽 오른쪽 위 아래`(HWPUNIT), 셀 안 여백은 `기본`으로 표 기본값을 다시 쓴다. 쪽 테두리는 `모든쪽`·`첫쪽만`·`첫쪽제외` 중 하나와 `머리말포함/제외`, `꼬리말포함/제외`를 쓴다. 변경 전후 검토에서 승인하면 편집과 기록을 함께 게시한다.
3. 기록이 있으면 현재 구역·셀·개체에서 같은 검토를 다시 만들고 승인한 경우만 편집한다. 기록은 바꾸지 않는다.
4. **업무 기록 AI 요청**과 **AI 재생과 기록 저장**은 명령 이름과 슬롯 번호만 모델에 보낸다(`set_section_page_border`, `set_section_parity_background`, `create_master_line`, `set_cell_fill`, `set_cell_padding`, `set_cell_size`, `set_table_margins`, `replace_object_text`). 기록된 값과 원문은 보내지 않는다. 응답이 고정 계획과 다르거나 문서 지문이 바뀌면 거절한다.
5. 반복 작업 기록 내보내기·가져오기(JSON)는 기존 수동 기록 교환 형식을 그대로 쓴다.

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 기록 당시 대상만 다시 바꾼다 | 대상 주소·원문·격자·용지와 이전 값을 저장하고 재생 직전에 다시 읽어 비교한다 | `capture`, `check`, `preview_recorded_*` |
| 기록 실패가 편집을 남기지 않는다 | 체크포인트 → 편집 → 기록 게시 → 실패 시 복원, 성공 시 이력·리비전 확정 | `publish_recorded_edit`, `*_with_recording` |
| 저장 형식이 값을 버리지 않는다 | 같은 형식 사본에 적용·저장·재열기하고 값과 셀 원문을 확인한다 | `TableObjectChange::preflight` |
| 모델에는 고정 계획만 보낸다 | 단계 이름과 슬롯만 직렬화하고 응답을 같은 계획과 비교한다 | `manual_recipe_extension::step`, `accept_response` |

## 2차 명령

[구역 구조 명령](../src/section_structure_recipes.rs) · [표·중첩 표·수식 명령](../src/nested_object_recipes.rs) · [업무 메뉴 입력](../src/preview_recipe_round_two.rs)

| 명령(기록 스키마) | 기록하는 대상과 기준값 | 재생 조건 |
| --- | --- | --- |
| `SetPageNumberPosition`(40) | 소유 문단과 원문, 파일 형식, 기존 쪽 번호 위치, 새 위치(위·아래 가운데) | 같은 형식이고 문단 원문과 기존 위치가 같을 때 |
| `SetPageHide`(40) | 쪽 번호, 소유 문단과 원문, 구역 용지, 감춤 전후 값 | 같은 쪽·문단·용지이고 이전 감춤 값이 같을 때 |
| `SetSectionGradient`(40) | 구역, 모든/홀수/짝수 쪽, 용지, 이전·새 그러데이션 | 용지와 이전 그러데이션이 같을 때 |
| `SetSectionPngBackground`(40) | 구역, 용지, 이전 배경 SHA-256, PNG 바이트(512 KiB 이하)와 SHA-256 | 용지와 이전 배경 지문이 같을 때 |
| `InsertSectionBreak`(40) | 캐럿 문단·바이트, 문단 원문, 엔진 나누기 지문 | 원문과 지문이 같을 때 |
| `MergeSections`(40) | 오른쪽 구역 번호, 엔진 합치기 지문 | 지문이 같을 때 |
| `EditTableSpan`(41) | 표 주소, 앵커·시작 셀 원문, 표 격자 지문, 병합 범위 또는 나눌 셀 | 원문·격자가 같고 엔진이 병합·나누기를 허용할 때 |
| `ReplaceNestedCellText`(41) | 중첩 셀 경로, 앵커 원문, 셀 원문 전체, 바꿀 바이트 범위와 문구 | 같은 경로·범위·원문일 때 |
| `ReplaceEquationScript`(41) | 쪽, 수식 개체 주소, 앵커 원문, 형식, 원래·새 스크립트 | 같은 형식·쪽·개체이고 원래 스크립트가 같을 때 |

2차 명령은 기록된 대상에서만 재생한다(다른 구역으로 옮기지 않는다). 검토는 같은 형식 사본에 적용·저장·재열기해 결과를 확인하고, 기록 게시 실패는 체크포인트로 되돌린다. 마스킹 AI 단계 이름은 `set_page_number_position`, `set_page_hide`, `set_section_gradient`, `set_section_png_background`, `insert_section_break`, `merge_sections`, `edit_table_span`, `replace_nested_cell_text`, `replace_equation_script`이며, 현재 캐럿 대상(문단·구역·캐럿·표)이 기록된 대상과 같을 때만 적용한다.

## 3차 명령

[중첩 표·사각형·그림 명령](../src/nested_object_recipes.rs) · [사각형 채움 래퍼](../../../engine/rhwp-wrap/src/rhwp/rectangle_fill.rs) · [JPEG·BMP 그림 래퍼](../../../engine/rhwp-wrap/src/rhwp/picture_formats.rs)

| 명령(기록 스키마) | 기록하는 대상과 기준값 | 재생 조건 |
| --- | --- | --- |
| `EditNestedTableSpan`(42) | 최상위 표 주소, 중첩 경로의 소유 셀·문단·개체 번호(깊이 8까지), 앵커 원문, 중첩 표 격자 지문, 병합 범위 또는 나눌 셀 | 경로를 다시 만들 수 있고 원문·지문이 같으며 엔진이 병합·나누기를 허용할 때 |
| `SetRectangleFill`(43) | 쪽, 사각형 개체 주소, 앵커 원문, 형식, 이전·새 단색 채움 또는 채우기 없음 | 같은 형식이고 기록된 쪽에 평범한 사각형이나 글상자로 그려지며 이전 채움이 같을 때 |
| `ResizeInlinePicture`(43) | 앵커 문단과 원문, 그림 개체 번호, 저장 확장자(`png`·`jpg`·`bmp`·`tif`), 내장 바이트 digest, 이전·새 크기 | 같은 그림·확장자·바이트이고 이전 크기가 같을 때 |

사각형 채움은 좌표·크기·변환을 다시 쓰지 않는 엔진 포트(`set_direct_rectangle_solid_fill_native`)를 쓰고, 무늬·그러데이션·그림·반투명 채움은 거절한다. 그림 크기는 JPEG·BMP도 PNG와 같은 구역 모델·자원·그림 상자 검사를 거친다. 마스킹 AI 단계 이름은 `edit_nested_table_span`, `set_rectangle_fill`, `resize_inline_picture`이며, 캐럿 문단이 기록된 앵커 문단과 같을 때만 적용한다. AI 재생으로 구역을 나누거나 합치면 캐럿을 새 구역 또는 남은 앞 구역의 첫 문단으로 옮긴다.

## 4차 변경

- 그림 크기 기록은 TIFF(`tif`)도 받는다. 업무 메뉴의 그림 넣기 명령은 PNG·JPEG·BMP·TIFF 파일을 받고, 네이티브 미리보기는 JPEG·BMP·TIFF를 엔진 변환 PNG로 그려 클릭으로 고르고 크기를 바꿀 수 있다.
- 글상자·캡션 문구 기록의 업무 메뉴 입력은 `문단 N: 문구`(1부터)로 첫 문단이 아닌 문단을 고른다. 다른 입력은 첫 문단을 바꾼다.
