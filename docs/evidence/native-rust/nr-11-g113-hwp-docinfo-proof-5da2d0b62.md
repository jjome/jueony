# NR-11 G113 HWP DocInfo 검수 후보

기준 커밋은 `5da2d0b62`다. `6760c428`의 바이트 검증 설계를 래퍼의 시험 모듈에만 연결했다.

- 첫 시험은 합성 HWP를 열고 별도 DocInfo 모델의 라틴 슬롯 끝에 TTF 선언 하나 및 글자 모양 하나를 준비한다. 고정 writer 출력은 기존 원시 레코드에 허용한 두 카운터 수정과 두 레코드 삽입을 적용한 기대 바이트와 정확히 일치해야 한다. 재파싱에서 기존 선언과 글자 모양 지문, 새 글자 모양의 7개 언어 ID를 대조한다. 원본 열린 모델의 본문, 이웃 참조와 직렬화는 준비 전후에 비교한다.
- 두 번째 시험은 라틴 슬롯 기존 선언 두 개, 기존 글자 모양 두 개, 별도 레코드 및 불투명 payload가 섞인 원시 합성 스트림을 사용한다. 레코드 위치와 두 카운터를 단언하고, 허용 변경을 되돌려 모든 원시 바이트를 비교한다. 기존 FACE_NAME 블록의 순서가 깨진 입력은 거절해야 한다.
- 이번 작업에서 Cargo 또는 Rust 컴파일은 실행하지 않았다. 시험 슬롯에서 writer가 원시 차이 단언에 실패하면 첫 실패 레코드 위치를 보존하고 HWP 제품 적용을 계속 보류한다. DocInfo 단위가 통과해도 수정된 본문 참조를 포함한 HWP 저장·재열기와 Undo는 별도 검증이 필요하다. HWPX 제품 경로는 변경하지 않았다.

고정 엔진을 준비한 Windows 작업트리에서 각각 실행한다.

```powershell
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::body_fonts::hwp_proof::g113_hwp_single_slot_doc_info_regeneration_requires_exact_raw_delta -- --exact --test-threads=1
cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::body_fonts::hwp_proof::g113_hwp_doc_info_oracle_preserves_opaque_records_and_language_order -- --exact --test-threads=1
```
