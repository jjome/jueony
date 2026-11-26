# NR-02 R04 두 줄 붙여넣기 검토의 문서 어댑터

기준 `e87bc9c73`. [R04 범위](../../features/16-architecture-and-validation.md#r04)와 148·149 아키텍처 및 이관 계획을 대조했다. 최근 공개 문서 소비자 검수 `bc9265834`는 HWP·HWPX 오류, 오래된 개정 및 Undo를 기록했다. 현재 앱의 N039 매크로는 정상 진입점에서 `FinalTwoLineReview`로 들어오지만, 이전 구현은 그곳에서 rhwp-wrap 문서를 직접 열고 검토·편집·재인코딩했다.

해당 사본 검토와 재열기 검증을 기존 어댑터로 옮겼다. 승인·충돌과 기록의 원자 경계는 기존 Host/Editing에서 같은 순서로 유지하며, 검토 증거는 어댑터에서만 엔진 값으로 읽는다. 공개 함수와 기록 형식, 오류 매핑, 라이브 버전·Undo를 교체하지 않았다. 현재 변경은 N039에 한정되며 다른 command/query의 wrapper 타입 이관은 별도다.

`git diff --check`를 통과했다. 257 공식 엔진은 수정하지 않았다. #17 링크 순번으로 이번에는 타입 검사 및 새 실행을 하지 않았다. 다음 Windows 라이브러리 순번의 정확 표적은 `final_two_line_local_approval_is_atomic_in_both_formats` 및 `final_two_line_v1_cannot_distinguish_original_character_format`이며, 앱 진입 회귀는 `native_final_two_line_macro_library_records_atomically`다.

후속으로 정확 `d89a0285146bbeb7541647117473c90625c68861`의 앱 라이브러리를 Windows GNU Rust 1.93.1에서 `--emit=metadata`로 타입 검사했다. 종료 0, 기존 `linked_observer.rs` 미사용 import 경고 1건. 29차 `6701e5068`의 잠금 파일·Cargo manifest·이력 어댑터는 동일했고 래퍼 차이는 `#[cfg(test)]` 보호 쪽 글꼴 단언뿐이었다. 그 배치의 의존 산출물을 읽기만 했다. 첫 명령은 호스트 proc-macro 경로 없이 E0463으로 실패해 보존했다. 보정본은 대상 rlib와 호스트 proc-macro 경로를 명시했다. 명령, 의존 SHA 목록, 최초·최종 로그는 `build/rhwp-wrap/validation-d89a02851-r04`에 있다. 이전 EXE의 실행 결과를 후보의 검증으로 인용하지 않는다.

46종은 `7a6c13b`의 기존 제공자 중립 기준선이다. 기존 체크리스트의 A 작업별 명령 이름과 `apps/editor/src/modules/document/public/wire-schema.mjs`를 기준으로 네이티브의 실제 승인 진입을 대조했다. 예를 들어 `merge_table_cells`는 네이티브 OpenAI의 단일 도구와 사각형 셀 병합 승인으로, `set_table_header`는 전용 단일 도구 및 제목행 검토로 들어간다. 레거시 `set_line_numbers`에 대응하는 네이티브 섹션 줄 번호는 별도 승인·Host/Editing 포트를 쓴다. 이 대조는 전체 46종의 동등성이나 모든 제공자의 실제 실행을 확정하지 않는다.

다음으로 남은 결합 두 곳은 `Jueony::stored_paragraph_style_basics`의 공개 `rhwp_wrap::ParagraphStyleBasics` 반환형과, `StoredPictureSelection::capture`가 `picture_document`에서 래퍼 문서 참조를 얻어 PNG를 직접 조회하는 내부 경계다. 이 두 곳은 이번 후보에 포함하지 않았다.
