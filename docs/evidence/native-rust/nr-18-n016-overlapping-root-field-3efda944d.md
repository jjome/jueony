# NR-18/N016 겹친 직속 표 셀의 누름틀 선택

기준 `3efda944d7221aef2d197bc21518820cfad2a13d`. 기존 `nr17-page-overlap.hwpx`에는 한 쪽에서 겹치는 두 직속 부유 표가 있다. 누름틀 조회는 엔진의 단일 hit 주소를 받은 뒤 해당 주소의 텍스트 런만 세므로, 다른 셀 프레임이 같은 위치에 있어도 그 런 수가 하나일 수 있다.

후보는 기존 누름틀 검증이 사용하는 렌더 트리에서 해당 점을 포함하는 보이는 셀 프레임도 센다. 텍스트 소유자가 정확하고 프레임도 하나인 경우에만 누름틀 선택을 제공한다. 겹침에서는 읽기·저장할 선택 후보를 제공하지 않는다. 일반 셀 포인터 동작, 미주, 기존 보기 스키마와 저장 레코드의 판독은 그대로다.

정확 표적은 `rhwp::cell_view::tests::overlapping_root_table_cells_do_not_offer_a_field_selection`이다. 기존 겹침 시료를 합성 소비하여 두 표에 각각 ID가 있는 누름틀을 놓고, 같은 형식으로 저장·재열기한 HWP와 HWPX에서 실제 셀 hit가 있는 겹침 지점 거절, 한 프레임 지점 허용, 직렬화 바이트 불변을 대조하도록 준비했다. 이 표적은 이전 동일 값 인접 셀 시험과 달리 겹치는 두 개의 독립 표를 사용한다.

`git diff --check` 통과. 시료의 두 부유 표와 겹침 허용 속성을 확인했다. Windows 가용 메모리가 약 0.66 GiB여서 신규 표적의 컴파일·실행은 보류했다. 실제 저장 상태의 오연결 재현 및 Windows 실행 판정은 남아 있다.

## 43차 래퍼 시험의 고정 시료

기준 `deee5b0c168f15b13ca16e469ac22c2f64afa17a`의 래퍼 테스트에서 `zip`·`roxmltree` 미의존 오류를 확인했다. Rust 시험에서 시료 생성만 제거하고 `n016-overlapping-fields.hwpx`를 직접 읽게 했다. 겹침 지점 거절, 독립 지점 허용, 저장 원본 인코딩의 SHA-256·바이트 비교는 같은 필터로 실행한다. 제품 코드, Cargo manifest·lock, 257패치 입력은 변경하지 않았다.

`scripts/native-verification/make-n016-overlapping-fields-fixture.ps1 -OutputPath <새 경로>`를 두 번 실행해 동일 SHA-256 `9d6d60e37bb57c497386e7df4b76d9de2fbea12d193d97901057551bfd58b06b`을 확인했다. XML을 별도로 파싱해 두 직속 부유 표의 원래 서로 다른 수평 오프셋, 공통 수직 오프셋 24000, 겹침 허용과 누름틀 ID 100–107을 확인했다. 다른 아카이브 항목과 원본 HWPX SHA-256 `eab07825d609f379f59206e08449c4368766f91aee3e97688776c20cb4f39d91`도 대조했다. 43차 빌드 오류 원본은 `build/nr26/batch43-g129/optional-wrapper.stderr.log`다. 이번에는 새 Rust 링크·실행을 시작하지 않았다.
