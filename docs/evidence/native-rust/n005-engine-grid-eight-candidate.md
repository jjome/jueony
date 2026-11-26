# NR-12 / NR-21 N005 엔진 격자 상한 후보

기준 `142f1cf1235abd410fa618c8fc882b3e8ffcc778`, 제품 상위 기준 `8d50f8ce2e0b98b2dd5f4a7bead0006192f7f9d1`. 공식 257패치 준비본 `ccf528d99a449241`의 매니페스트 SHA-256은 `d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293`이다.

정확한 엔진 근거는 준비본 `src/document_core/commands/table_ops/subdivision_grid.rs`의 `DocumentCore::split_cell_on_grid_native`다. 함수 시작에서 각 축 `1..=8`과 곱 2 이상을 요구한다. 두 축의 원래 경계와 절단 경계를 합친 뒤 `nr * nc > 200`이면 거절한다. 이는 생성된 객체 수와 별개로 병합이 덮는 위치를 포함하는 격자 크기다. `DivisionAxis::new`는 각 새 조각을 최소 200 HWPUNIT으로 검사한다. 엔진은 나머지를 첫 조각에 둘 수 있지만 제품은 기존 확장 격자의 정확 나눔 요구를 유지한다.

제품 후보는 공용 치수 파서와 래퍼에 축당 8을 적용하고, 평면 비병합 대상의 결과 격자 예산을 `(기존 행 + 추가 행) × (기존 열 + 추가 열)`로 계산한다. 200 초과는 편집 전 거절한다. 기존 소유·쪽·병합·문자 조판·서식·재열기·원복 검사는 유지한다. A032 범위를 사용하며 기타 도구는 변경하지 않았다.

## 준비된 시험

- `rhwp::cell_subdivision::tests::five_to_eight_tracks_preserve_both_formats_under_existing_proofs`는 한 축 이상 5~8인 48개 치수 × HWP/HWPX를 시험한다. 정수 치수, 첫 칸 원문·직접 서식, 이웃, 재열기·체크포인트 Undo/Redo 및 좁거나 비정수 분할인 음성 시료를 포함한다.
- `rhwp::cell_subdivision::tests::subdivision_rejects_over_budget_and_outside_axes_without_changes`는 10×14 원본에 8×1을 요청해 예상 238 위치를 거절하는 경우와 9행·9열·0행·1×1을 두 형식에서 검사한다.
- `native_openai_n005_hwp_5x5`와 `native_openai_n005_hwpx_5x5`는 기존 수동·Agent·저장·Undo/Redo 하니스를 재사용한다. 회귀 표적은 양형식의 기존 4×4다.

39차 #17 링크 전에는 새 Cargo, rustc 또는 링크를 시작하지 않는 조건에 따라 소스와 정적 diff만 확인했다. 위 시험의 타입 검사 및 실행, 5~8축 양성·음성 결과와 HWND는 대기 중이다. 앞서 통과한 5트랙 프로브는 선행 커밋의 근거이며 이 후보 실행 결과와 구분한다.
