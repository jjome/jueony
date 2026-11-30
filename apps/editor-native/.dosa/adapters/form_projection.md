# 업무 양식 투영 어댑터

이 문서는 `apps/editor-native/src/adapters/form_projection.rs`와 대응한다. 래퍼가 조사한 직접 평면 표 양식과 직접 머리말·꼬리말 양식을 양식 채우기에 넘긴다. [어댑터 뒤로 옮긴 래퍼 호출](engine_calls.md) · [업무 양식 필드](../../src/business_form_fields.rs)

## 자기 계약과 사용 계약

`RhwpWrap::flat_table_form`은 `TableFormProjection`, `RhwpWrap::direct_story_form`은 `StoryFormProjection`을 돌려준다. 두 투영은 래퍼의 격자·이야기 소유자·구조 지문을 숨긴 채 보관한다. 호출자는 다음만 쓴다.

| 호출 | 결과 |
| --- | --- |
| `rows()` | 원본 순서의 `FormSourceRow` 목록. 각 행은 글자, 글자마다의 글자 모양 ID, 대상 주소를 갖는다 |
| `same_grid` · `same_story_owners` | 편집·재열기 뒤에도 같은 표·쪽·셀 사각형 또는 같은 쪽별 이야기 소유자인지 |
| `preserves_structure` | 위 조건과 글자 외 구역 레코드·자원이 모두 같은지 |

`FormSourceTarget`은 Jueony 주소만 쓴다. `Source`는 표 양식의 본문·셀 문단과 열 병합 수·두 문단 셀 여부, `Body`는 이야기 양식의 본문 문단과 편집 가능 여부, `Story`는 머리말·꼬리말 주소와 문단·표시 쪽이다.

## 로컬 IPR

1. 래퍼 양식을 그대로 감싼다.
2. 행을 요청받으면 래퍼 주소를 Jueony 주소로 바꾸고 글자와 글자 모양을 복사한다.
3. 비교 요청은 래퍼의 판정을 그대로 돌려준다. 양식 채우기는 원본·편집본·재열기본의 행과 구조가 모두 맞을 때만 저장한다.
