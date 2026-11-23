# NR-19 중첩·병합 표 셀 읽기 전용 투영

2026-11-24 · Windows GNU Rust 1.93.1 · 준비 엔진 `1bf746d86ab660f6`

`rhwp_wrap::Document::project_table_cells(PageRange)`는 본문 렌더 트리를 읽는다. 쪽마다 보이는 셀을 렌더 순서로 반환한다. 표의 키는 구역과 최상위 본문 문단, 바깥에서 안쪽으로 이어지는 컨트롤·모델 셀·셀 문단 경로, 해당 표의 로컬 컨트롤이다. 검사기에서 셀을 표별로 묶을 때 이 키 전체를 비교한다.

셀은 원본 모델 인덱스와 병합된 행·열의 반개방 범위를 가진다. 행과 열 범위의 곱에 포함되는 별칭은 모두 같은 셀을 가리킨다. 쪽 분할 조각은 렌더 박스와 조각 표시를 따로 유지한다. 문자 범위는 셀 문단별 유니코드 스칼라의 반개방 범위다. 물리적으로 소속된 셀, 렌더 경로, 원본 문단의 문자열이 모두 일치하는 구간만 담는다. 머리말·꼬리말·미주 같은 특수 영역과 글상자 내부의 표는 이번 본문 투영 범위 밖이다.

기존 두 형식 중첩 표에서 바깥과 안쪽의 로컬 컨트롤 번호가 모두 0이다. 안쪽 경로에 부모의 컨트롤 0, 모델 셀 0, 셀 문단 1이 포함된다. 부모 셀 다음에 안쪽 네 셀이 나오며, 이어서 바깥 표의 나머지 세 셀이 나온다. 안쪽 첫 두 셀에서 각 셀 문단 0의 문자 범위 `0..5`를 확인했다. 합성 첫 행 병합 표의 표준 셀은 모델 인덱스 0이며 별칭 (0, 0)과 (0, 1)을 `rows=0..1`, `columns=0..2`로 반환한다.

검사에 사용한 스크립트와 캐시 기반 Rust 프로브는 작업 트리의 `build/rhwp-wrap/task13/run-table-projection.ps1`, `table-projection-probe.rs`에 있다. 중첩 입력은 작업 13번의 기존 양형식 audit 자료를 사용했다. 병합 입력은 빈 문서의 2×2 표 첫 행을 병합해 손실 보고서가 비어 있는 HWP와 HWPX로 저장했다.

문자 포함 병합 표에는 `한글🧭A`를 넣었다. 두 형식 모두 병합 셀의 문단 0에서 `0..3`과 `3..4`를 반환했다. 유니코드 보충 평면 문자도 스칼라 하나로 계산한다. 세 문서 유형의 양형식 쌍에서 쪽과 셀 투영 전체가 일치했고, 반복 호출 및 호출 전후 재인코딩 결과가 같았으며 입력 파일 바이트도 유지됐다.

`cargo build --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-doc` 및 `run-table-projection.ps1`이 성공했다. 로그는 `build/rhwp-wrap/task13/table-projection-build.log`와 `table-projection-test.log`에 있다.

## CLI 검사 연결

`jueony-doc audit <source> 1`에서 기존 JSON과 추가 `projected_cell_issues`를 별도로 대조했다. HWP·HWPX 네 쌍에서 기존 출력이 보존됐고 두 형식의 추가 결과가 일치했다. 중첩 표, 빈 병합 표, 정상 한영 문자를 담은 병합 표는 추가 경고가 없었다. 열 폭을 각각 1,200 HWPUNIT으로 좁힌 뒤 첫 행을 병합하고 72pt 한글 한 글자를 넣은 경우 두 형식 모두 모델 셀 0, 열 `0..2`, 셀 문단의 문자 `0..1`에 `text_outside_cell` 한 건을 냈다. 여덟 입력의 SHA-256이 유지됐다.

직접 투영 테스트는 같은 로컬 컨트롤 번호를 가진 서로 다른 중첩 표 사이의 겹침과 닿기만 하는 모서리를 거절한다. 동일한 전체 소유 경로의 안쪽 셀 겹침, 병합 셀과 같은 표의 일반 셀 겹침 및 글줄 넘침을 보고한다. 분할 셀 글줄의 쪽 절단 경계는 제외한다. 검사 명령은 `cargo test --locked --offline --target x86_64-pc-windows-gnu --lib layout_audit::` 및 `--bin jueony-doc`이다. 작업 트리의 `build/rhwp-wrap/task13`에 `test-projected-audit.ps1`, `verify-projected-audit.ps1`, `projected-audit-*.log`를 보존했다.
