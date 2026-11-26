# NR-12 N006 중첩 표 아래쪽 캡션 추가 경계

기준 `4369a8815`, 고정 엔진 `2d33cc40da36477e`(256패치). 한 쪽의 캡션 없는 깊이 1 중첩 표에 평문 한 줄을 추가하는 범위를 조사했다. HWP·HWPX 모두에서 제품에 연결할 안전한 네이티브 포트를 확인하지 못했다.

- 고정 엔진 `document_core/commands/table_ops/nested_caption_attach.rs`는 소유 주소와 한 쪽 배치를 검증하고, 원래 문서의 스타일로 캡션을 생성하며, 간격 283 HWPUNIT과 조판을 관리한다. 이 검사의 두 진입점은 `pub(crate)`다. Windows의 동일 고정 RLIB를 외부에서 호출하는 메타데이터 컴파일에서 두 함수 모두 `E0624`였다. 공개 브라우저 메서드의 오류 반환은 `JsValue`로 변환되므로 네이티브 트랜잭션에서 사용할 오류 계약이 없다.
- `attach_caption_at` 공개 네이티브 포트는 본문의 도형 전용이다. 합성 HWP·HWPX의 중첩 표가 있는 본문 앵커를 넘기면 두 형식 모두 `ok:false`였고 구역 모델 지문이 그대로였다.
- 공개 모델 기본값과 문서의 기존 스타일만으로 아래쪽 한 줄을 구성한 대조군은 양형식 재열기에서 원문과 방향, 저장 줄 한 개를 돌려줬다. 두 형식 모두 간격은 0이었다. 이 대조군에는 레거시 추가의 간격과 부모·이웃 배치 보존에 대한 보증이 없다.

Windows 래퍼 `table_projection::paper_boundary_tests --test-threads=1 --nocapture` 6개가 통과했다. 고정 엔진 준비 후 `cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --jobs 1 table_projection::paper_boundary_tests -- --test-threads=1 --nocapture`로 재현한다. 원시 출력, 외부 가시성 소스와 진단은 작업트리의 `build/nr12-n006-attach`에 있다.

재착수에는 기존 중첩 검사와 원자적 적용을 네이티브 `Result<_, HwpError>`로 전달하는 소유 주소 기반 포트가 필요하다. 수동 메뉴 1843, 생성 성공 및 Undo/Redo는 이 검증 범위에서 실행하지 않았다.

조사 표적 소스는 로컬 후보 `a531278f7`에 있다.
