# NR-11 G113 단일 HWPX 언어 슬롯 래퍼 후보

기준 `8143f8940cc497f252b68d2a786af7fe37ad0b1a`. 앱 메뉴와 공개 래퍼 포트는 연결하지 않았다. 래퍼 내부 시험만 문서 A의 실제 언어별 로컬 ID에서 확인한 단순 TTF 일곱 개를 읽을 수 있다. 문서 B에서 같은 슬롯마다 정확한 TTF를 찾고, 누락 슬롯이 하나이며 ID에 여유가 있을 때만 새 선언 한 개를 계획한다. 이름이 같은 REP와 중복 선언, 두 슬롯 누락, 잘못된 UTF-8 편집 범위는 거절한다. 원시 DocInfo 또는 그 출처가 있는 대상과 HWP 입력은 적용 전에 거절한다.

계획한 얼굴과 글자 모양을 기존 `atomic_edit` 원복 경계에서 한꺼번에 적용한다. 현재 편집의 구역 지문, 나머지 구역, 전체 문서 리소스와 원시 DocInfo 검사를 유지한다. 추가 경로에서는 일곱 얼굴 테이블의 레코드 모델 지문과 개별 원시 레코드 지문도 계획값과 대조한다. 일반 `set_body_font_ids`는 선언 추가 없이 기존 경로를 사용한다.

합성 표적은 HWPX의 단일 슬롯 추가, 나머지 여섯 테이블과 대상 기존 레코드 지문, 원문·이웃 참조, 동형식 사본 재열기, 문서 A의 바이트 보존, 체크포인트 한 번으로 선언과 글자 참조 복원, 동일 이름 REP와 HWP 무쓰기 거절을 검사한다. HWP는 성공 회귀가 아니다. HWP의 FACE_NAME과 언어별 개수 및 raw provenance를 안전하게 보존하는 단일 슬롯 갱신은 남아 있다. 앱의 선택·버전·보호 및 한 Undo의 제품 결합은 이 검증 이후 범위다.

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --lib g113_single_hwpx_slot_transfer_is_checkpointed_and_hwp_is_rejected
```

40차 중 새 빌드를 하지 않았다. `git diff --check`만 통과했으며 신규 시험·왕복 결과는 미확정이다. upstream 변경, 폰트 내장 및 시스템 설치는 없다.
