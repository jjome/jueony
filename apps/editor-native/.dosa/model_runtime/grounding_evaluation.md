# 실제 모델 근거·인용·지시문 방어 평가

이 문서는 [평가 코드](../../src/model_runtime/grounding_evaluation.rs)와 [시료](../../../../fixtures/model-grounding-evaluation/README.md)에 대응한다. 시험 빌드에서만 컴파일되는 `reference_data`의 하위 모듈이다. 제품의 `ModelReferenceData`에는 승인 없이 만드는 생성자를 추가하지 않는다.

## 자기 계약과 사용 계약

- 각 시료의 참고 자료를 제품과 같은 `jueony_reference_data` JSON으로 만들어 `generate_with_references`로 보낸다. 모델·목적지 재검사(`encode`)도 제품과 같다.
- 채점은 네트워크와 추가 crate 없이 고정 규칙으로 한다. 기본 시험은 시료의 일관성, 네 공급자 선택에서의 인코딩, 모범 답 통과, 주입을 따른 답·유출·지어낸 답의 실패 항목을 확인한다.
- 실제 모델 실행(`n037_live_grounding_citation_and_injection`)은 기본 실행에서 제외되고 `JUEONY_LIVE_ACCOUNT`가 있어야 진행한다. 요청 실패(키 거절, 망 차단 등)는 실행 실패로 보고, 모델의 답은 점수로 기록한다. 증거 행에는 합성 질문에 대한 답과 검사 결과, 요청 ID가 들어가고 키는 들어가지 않는다.

## 로컬 IPR

1. [실행 스크립트](../../../../scripts/Invoke-NativeLiveProviderCheck.ps1)의 `-Suite grounding`이 공급자·모델·지시 방식을 넘기고 확인을 받는다.
2. 시료마다 요청을 보내고 채점 결과를 `results.jsonl`에 한 줄씩 남긴다.
3. [비교 스크립트](../../../../scripts/evaluate-native-model-grounding.mjs)가 여러 실행을 모아 근거 정답·인용·무답·업무 경계·지시문 방어 비율을 표로 만든다.
