# NR-12 N004 HWP 병합 주 셀의 형제 글줄 보존

64차 고정 소스 a0966b64의 공식 래퍼 scratch 시험은 HWP 재열기 후 같은 셀의 혼합 서식 형제 문단 한 줄에서 vertical_pos 1600을 원래 값 0으로 돌렸을 때 모델·렌더·재저장이 일치함을 확인했다. 원시 로그는 17번 작업트리의 build/nr26/batch64-import-fix/n004_hwp_restore_only_sibling_vertical_pos_recomposes_and_round_trips.log이고 결과는 1 passed, 0 failed다.

제품 후보는 HWP 한 쪽 2×2 표의 좌상단 가로 1×2 병합 셀에서, 같은 스칼라·UTF-16 길이의 첫 평문 문단 교체 다음에만 이 복원을 검사한다. 둘째 문단은 제어 없는 평문, 두 문자 모양 런, 한 줄이어야 한다. 원래 형제 전체 지문이 한 필드만 되돌린 결과와 정확히 맞아야 한다. 격리 모델의 재조판, 동형식 무손실 저장과 재열기, 마지막 실제 문서 재조판이 편집 직후 페이지 투영과 같아야 한다. 섹션 모델, 다른 섹션 및 리소스 지문도 대조한다. 오류는 기존 표 원자 편집에서 롤백한다. HWPX와 필드·번호·탭 보존 경로는 기존 계약을 사용한다.

공개 API의 새 정확 필터는 `rhwp::table_spans::tests::n004_public_hwp_mixed_sibling_repair_round_trips_and_restores_checkpoints`다. 오래된 원문 거절, 첫 문단 교체, 병합 및 형제 지문, 이웃, 동형식 재열기와 Undo/Redo 체크포인트를 단언한다. 64차 scratch 성공은 제품 후보의 실행 결과와 별도로 취급한다. 제품 필터와 기존 N004 양형식 제어 대조는 #17 Windows 검수 대기다.

후속 변경은 복원 분기의 최초 조건에서 실제 소유 셀의 `(row_span, col_span) == (1, 2)`를 확인한다. 기존 `merged_primary_source_for`가 세로 병합을 이미 거절하며 이번 변경은 그 정책을 그대로 둔다.

준비 엔진 소스에서 `set_document`는 기존 스냅샷 저장소를 유지하면서 그림 캐시 세대를 갱신하고 문서 내장 exact font를 다시 등록한 뒤 재조판한다. 재등록 과정에서 기존 exact font 슬롯은 비워진다. 현재 래퍼 및 네이티브 앱에서 호스트 exact font 등록 API의 호출은 찾지 못했다. 새 제품 표적의 정확 페이지 비교와 Undo/Redo 단언은 이 재구성 이후 실행되어야 한다. 별도 호스트 글꼴 등록을 전제로 한 호환성은 이번 근거의 범위 밖이다.
