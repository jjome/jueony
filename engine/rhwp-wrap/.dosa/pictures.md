# 본문 PNG 어댑터

이 문서는 `engine/rhwp-wrap/src/rhwp/pictures.rs`와 대응한다. 현재 본문의 직속 그림을 식별하고 정지 PNG의 원래 바이트를 읽거나 일반 본문에 넣는다. [구현](../src/rhwp/pictures.rs) · [공개 계약](lib.md)

입력은 압축 상태 최대 16 MiB와 각 축 최대 4096픽셀의 정지 PNG다. PNG 청크 경계, 최종 `IEND`, 디코딩 결과를 확인하고 변환 없이 원본 바이트를 임베드한다. 표시 치수는 입력 픽셀 치수와 독립적이며 가로쓰기 한 단 구역의 본문 영역 안에 들어가야 한다.

고정 rhwp의 `insert_picture_native`와 `set_picture_properties_native`가 한 트랜잭션에서 그림과 글자처럼 취급 상태를 만든다. 요청한 논리 문자 경계와 주변 글자 모양, 지정된 물리 치수와 실제 조판 영역, 영향을 받지 않는 문서와 기존 자산, 저장 대상 PNG를 대조한다. [HWP·HWPX와 입력 검증](../tests/pictures.rs)

## 자기 계약과 사용 계약 · G063 쪽 붙이기

[공개 식별·붙이기 포트](../src/lib.rs#L1831)는 물리 쪽과 직속 PNG 주소, 본문 문단, UTF-8 앵커와 내장 자원의 일치를 요구한다. 최대 32쪽의 단일 구역·가로쓰기·한 단과 명시적 쪽별 문단을 지원한다. 복합 소스, 캡션·겹치는 개체, 기본 문단·글자 모양 밖과 마지막 일반 문단 끝 이외의 대상은 거절한다.

## 로컬 IPR · PNG 쪽 복제

[붙이기 구현](../src/rhwp/pictures.rs#L104)은 한 체크포인트에서 쪽 나누기·텍스트·직접 PNG 삽입을 실행한다. 기존 쪽 조판, 새 쪽 배치와 앵커, 새 내장 자원의 바이트·크기를 대조하고 실패 시 복원한다. 새 자원은 원본 바이트를 복제한다. [소유자 검증](../../../docs/evidence/native-rust/nr-13-g063-single-png-page-owner.md) · [255패치 양형식 붙이기 검증](../../../docs/evidence/native-rust/nr-13-g063-png-body-page-append.md)
