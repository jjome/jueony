# NR-02 R04 두 줄 붙여넣기 검토의 문서 어댑터

기준 `e87bc9c73`. [R04 범위](../../features/16-architecture-and-validation.md#r04)와 148·149 아키텍처 및 이관 계획을 대조했다. 최근 공개 문서 소비자 검수 `bc9265834`는 HWP·HWPX 오류, 오래된 개정 및 Undo를 기록했다. 현재 앱의 N039 매크로는 정상 진입점에서 `FinalTwoLineReview`로 들어오지만, 이전 구현은 그곳에서 rhwp-wrap 문서를 직접 열고 검토·편집·재인코딩했다.

해당 사본 검토와 재열기 검증을 기존 어댑터로 옮겼다. 승인·충돌과 기록의 원자 경계는 기존 Host/Editing에서 같은 순서로 유지하며, 검토 증거는 어댑터에서만 엔진 값으로 읽는다. 공개 함수와 기록 형식, 오류 매핑, 라이브 버전·Undo를 교체하지 않았다. 현재 변경은 N039에 한정되며 다른 command/query의 wrapper 타입 이관은 별도다.

`git diff --check`를 통과했다. 257 공식 엔진은 수정하지 않았다. #17 링크 순번으로 이번에는 타입 검사 및 새 실행을 하지 않았다. 다음 Windows 라이브러리 순번의 정확 표적은 `final_two_line_local_approval_is_atomic_in_both_formats` 및 `final_two_line_v1_cannot_distinguish_original_character_format`이며, 앱 진입 회귀는 `native_final_two_line_macro_library_records_atomically`다.
