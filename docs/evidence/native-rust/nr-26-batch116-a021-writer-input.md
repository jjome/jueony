# NR-26 116차 A021 최종 HWPX 저장 입력 검수

정규 엔진 259 `41f7050456583572`의 115차 진단 사본에 writer 입력 검수 패치 SHA-256 `4c66f5312780ed42de3d62903abdeef11d2d929bd5bd8e6b9f82c7e11e6806c6`를 더했다. Windows 엔진·래퍼 복사 범위와 결과 지문을 확인했다. 봉인 실행 파일 SHA-256 `24fd6e110b37e3607234b481f91158de8d0bd623ea49b9f0be521e4e121815c8`.

| `rhwp::header_footer::tests` exact | 실행 | 종료 |
| --- | --- | --- |
| `a021_final_hwpx_writer_input_preserves_blank_story_delta` | 1 | 0 |
| `a021_created_header_screen_run_owner_after_reopen` | 1 | 0 |
| `a021_zip_identity_rejects_ambiguous_or_changed_body` | 1 | 0 |
| `a021_empty_story_append_source_authority_matrix` | 1 | 0 |

빈 전체 쪽 머리말과 꼬리말을 각각 추가했을 때 HWPX 원본의 권한과 vpos, 편집 및 최종 저장 입력의 본문 행과 오프셋, 예상 구역과 리소스 범위, 원본 출처 및 저장 문맥이 일치했다. 역변환은 원래 문맥을 복원했고 기존 또는 완료된 투영 자료가 없음을 확인했다. 무편집 상태와 편집 직후, 롤백의 strict layout 비교에서 페이지 수·run·bounds·기준선·비텍스트 필드가 일치했다.

이번 검증 범위는 합성 문서의 저장 입력까지다. 실제 writer가 범위가 제한된 한 행을 방출하도록 연결하고, ZIP 조작 없이 저장·재열기 및 다중 소유자 거절을 확인하는 작업이 남아 있다. 원시 파일은 로컬 `build/nr26/preserved-batch116-a021`에서 확인할 수 있다. `results.json` SHA-256은 `bb6f0647bedcc9367d29c59b83d4144d37222df8905d90e9f08783161c4d04e3`이다.
