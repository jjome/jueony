# 문서 엔진 소비자 계약

이 문서는 `apps/editor-native/src/contracts.rs`와 대응한다. 문서 편집 서비스는 `DocumentEngine`으로 생성, 바이트 열기, 본문 문단 조회, 범위 교체, 형식 인코딩을 요청한다. [편집 서비스](domain/services/editing.md)

## 자기 계약과 사용 계약

`replace`가 실패하면 엔진 문서 내용은 유지된다. `checkpoint`와 `restore`는 편집 전의 같은 문서 상태를 캡처하고 복원한다. 체크포인트의 구현 표현은 소비자에게 전달되지 않는다. `encode`는 바이트를 반환하며 파일 저장 경로는 별도 계약이 맡는다. `DocumentError`는 문서의 실패 의미를 표현한다. 문단과 범위에 사용하는 값은 Jueony 모델이 정의한다. [문서 버전과 범위](domain/model.md)

## 로컬 IPR

계약에 나온 대상과 효과는 편집 서비스와 엔진 구현이 함께 확인한다. 편집 서비스가 요청 버전과 범위를 판정한다. 엔진 어댑터는 검증된 대상으로 편집하고 원래 문서에 영향이 남는 실패를 방지한다. [문서 엔진 어댑터](adapters/rhwp_wrap.md)
