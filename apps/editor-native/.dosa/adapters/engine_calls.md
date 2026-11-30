# 어댑터 뒤로 옮긴 래퍼 호출

이 문서는 `apps/editor-native/src/adapters/engine_calls.rs`와 대응한다. host, 편집 서비스, Windows 앱 모듈이 `rhwp-wrap`을 직접 부르던 지점을 문서 엔진 어댑터의 진입점으로 모은다. [문서 엔진 어댑터](rhwp_wrap.md) · [래퍼 공개 계약](../../../../engine/rhwp-wrap/.dosa/lib.md)

## 자기 계약과 사용 계약

각 진입점은 Jueony 값(문단·위치·쪽·개체 주소, `DocumentError`)을 받고 돌려준다. 호출자는 래퍼 타입의 이름을 쓰지 않는다. 주소·오류 번역 함수는 부모 모듈 `adapters/rhwp_wrap.rs`의 비공개 함수를 그대로 쓴다.

| 묶음 | 진입점 |
| --- | --- |
| 새 문서 기본값 | `BlankTemplate` — 빈 틀 생성, 용지·글꼴 기본값 적용, 언어별 글꼴 선언 조회, 엔진 문서로 인계 |
| 승인 근거 타입 | `BodyPagePaperPastePlan`, `PngBodyPageSource`, `PngBodyPageTransfer` — 엔진이 만든 승인 근거를 불투명하게 보관하고 필요한 값만 접근자로 노출 |
| 본문 읽기 | `body_span_text`, `read_body_section_projection`, `body_line_range`, `visible_body_line_end`, `viewport_body_line` |
| 구역·서식 판정 | `section_break_fingerprint`, `section_merge_fingerprint`, `matching_body_weight_copy_format`, `matching_cross_document_body_weight_copy_format`, `body_page_paper_source` |
| 스타일 | `character_style_link`, `set_character_style_definition`, `export_portable_paragraph_styles`, `export_portable_styles`, `engine_portable_styles`(가져오기 패키지 조립) |
| 개요 번호 묶음 | `export_body_outline_binding`, `checked_body_outline_binding_level` |
| 비교·이야기 근거 | `comparison_source_sum_table`(Jueony `ComparisonSumTable`), `story_evidence`(Jueony `StoryEvidence`) |
| 그림 배치 | `prove_inline_png_placement` — 그림자 사본에서 떠 있는 PNG를 인라인으로 바꿔 같은 형식으로 저장·재열기한 뒤 `InlinePngPlacementProof`만 돌려준다 |
| 기타 | `supports_body_cell_subdivision_dimensions`, `encode_blank_story_review_copy` |

업무 양식의 평면 표·직접 이야기 투영은 [양식 투영 어댑터](form_projection.md)에 있다.

## 로컬 IPR

1. 앱 주소를 래퍼 주소로 바꾼다.
2. 래퍼의 동기 결과를 받는다.
3. 성공 값은 Jueony 모델로, 실패는 옮기기 전 호출부가 쓰던 것과 같은 `DocumentError`로 돌려준다. 승인 근거가 더 이상 맞지 않는 쪽 붙이기는 `StaleVersion`이다.
