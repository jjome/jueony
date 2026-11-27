# 54차 N011 실제 스타일 소스 ID 준비

기존 `58685dcc57318ddc3cdd263e2b68237dbfbc67db`를 보존했다. 이 임시 기준에는 근거 및 래퍼 진단 `84f300f7`이 없어 `1f47e6c1e)로 먼저 적용했다. 이어 N011 `7a7e103c`를 `5ee61b606`으로 적용했다. 두 패치는 충돌 없이 적용됐고 stable patch ID가 각 원본과 같다.

관측한 로컬 main `9497ee05c1bbaf427ab0cdac4a0f954332cd46cb`에는 공식 257 검수에 사용한 `84f300f7`이 이미 포함돼 있다. 실제 54차 기준을 정할 때 해당 ancestry를 확인하고, 포함돼 있으면 N011만 올린다.

53차 G038과 공유하는 `window_body_style.rs`에서 G038은 중첩 표 두 리프 순서 검수, N011은 내보낸 스타일의 정확한 선언 ID·이름 선택 및 HWP 재열기·Undo 검수다. 변경 구간은 겹치지 않는다. 래퍼 `paragraph_alignment.rs`도 공유하지만 G038은 엔진 매핑 구현, N011은 기존 공개 포트를 호출하는 독립 시험이다. 이번 패치로 제품 가드를 변경하지 않았다.

- 격리 앱 `--features native-isolated-desktop-tests` 정확 필터 `window::window_body_style::tests::native_style_export_save_dialog_and_import_roundtrip`
- 래퍼 `--lib` 정확 필터 `rhwp::paragraph_alignment::tests::n011_probe_hwpx_style_copy_into_hwp_body_style`

소스 등록, ancestry, stable patch ID 및 `git diff --check`를 확인했다. Cargo, 링크와 실행은 하지 않았다.
