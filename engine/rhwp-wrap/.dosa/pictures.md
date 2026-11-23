# 본문 PNG 어댑터

이 문서는 `engine/rhwp-wrap/src/rhwp/pictures.rs`와 대응한다. 현재 본문의 직속 그림을 식별하고 정지 PNG의 원래 바이트를 읽거나 일반 본문에 넣는다. [구현](../src/rhwp/pictures.rs) · [공개 계약](lib.md)

입력은 압축 상태 최대 16 MiB와 각 축 최대 4096픽셀의 정지 PNG다. PNG 청크 경계, 최종 `IEND`, 디코딩 결과를 확인하고 변환 없이 원본 바이트를 임베드한다. 표시 치수는 입력 픽셀 치수와 독립적이며 가로쓰기 한 단 구역의 본문 영역 안에 들어가야 한다.

고정 rhwp의 `insert_picture_native`와 `set_picture_properties_native`가 한 트랜잭션에서 그림과 글자처럼 취급 상태를 만든다. 요청한 논리 문자 경계와 주변 글자 모양, 지정된 물리 치수와 실제 조판 영역, 영향을 받지 않는 문서와 기존 자산, 저장 대상 PNG를 대조한다. [HWP·HWPX와 입력 검증](../tests/pictures.rs)
