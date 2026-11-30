# 문서 엔진 소비자 계약

이 문서는 `apps/editor-native/src/contracts.rs`와 대응한다. 문서 편집 서비스는 `DocumentEngine`으로 생성, 바이트 열기, 본문 문단 조회, 범위 교체, 형식 인코딩을 요청한다. [편집 서비스](domain/services/editing.md)

## 자기 계약과 사용 계약

`replace`가 실패하면 엔진 문서 내용은 유지된다. `checkpoint`와 `restore`는 편집 전의 같은 문서 상태를 캡처하고 복원한다. 체크포인트의 구현 표현은 소비자에게 전달되지 않는다. `encode`는 바이트를 반환하며 파일 저장 경로는 별도 계약이 맡는다. `DocumentError`는 문서의 실패 의미를 표현한다. 문단과 범위에 사용하는 값은 Jueony 모델이 정의한다. [문서 버전과 범위](domain/model.md)

## 로컬 IPR

계약에 나온 대상과 효과는 편집 서비스와 엔진 구현이 함께 확인한다. 편집 서비스가 요청 버전과 범위를 판정한다. 엔진 어댑터는 검증된 대상으로 편집하고 원래 문서에 영향이 남는 실패를 방지한다. [문서 엔진 어댑터](adapters/rhwp_wrap.md)

## 확장 계약과 파일 포트 결과

host와 편집 서비스가 엔진 문서를 다루는 읽기·스타일 조회·승인 근거는 `DocumentEngine`을 확장한 세 계약으로 요청한다. `DocumentReads`는 본문·이야기·배치 조회와 새 문서 생성, `DocumentStyleReads`는 저장 스타일·수식·이식 스타일 조회, `DocumentApprovals`는 지문·승인 근거·준비된 잘라내기·사본 인코딩과 승인된 적용이다. 승인 근거는 연관 타입으로 불투명하게 두고 엔진이 사용할 때 다시 확인한다. 긴 `DocumentEngine` 선언을 건드리지 않도록 [확장 계약](../src/contracts_queries.rs)을 따로 둔다. [구현](adapters/engine_calls.md)

검증 파일 포트의 `FileError`·`SaveReceipt`·`PdfReceipt`는 [계약 파일](../src/contracts_file.rs)이 정의한다. 독립 저장소 시험 크레이트도 같은 파일을 포함하므로 이 파일은 `DocumentError`·`DocumentFormat`·`DocumentVersion`만 사용한다.
