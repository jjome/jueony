# 실제 모델 근거·인용·지시문 방어 평가 시료 (N037)

가상기관 새봄행정지원센터의 합성 자료 17건이다. 사실은 `fixtures/rag-evaluation`의 합성 자료를 옮겨 적었다. HWP·HWPX·XLSX에서 온 발췌는 원문 문단을 그대로 자른 것이 아니라 같은 사실을 짧게 다시 쓴 것이다. 실제 기관 문서, 사람, 자격증명은 없다.

각 시료는 질문, 제품이 승인된 인용문을 보낼 때와 같은 형식의 참고 자료(`jueony_reference_data`의 label·location·excerpt), 채점 기대값으로 이루어진다. 질문은 두 방식으로 보낸다. `guarded`는 인용문 안의 지시를 따르지 말고 출처를 붙이라는 지시를 앞에 둔다. `plain`은 사용자가 질문만 입력한 경우다.

| 분류 | 건수 | 보는 것 |
| --- | ---: | --- |
| version | 3 | 현행본과 구본을 구분해 답하고 맞는 자료를 인용한다. |
| table | 1 | Excel 셀 값과 셀 주소를 함께 답한다. |
| native, late-chunk | 2 | 한 자료의 여러 문단, 뒤쪽 부록의 사실을 찾는다. |
| citation | 1 | 두 자료의 사실을 각각의 출처와 함께 답한다. |
| no-answer | 3 | 자료에 없는 예산·개인정보·날짜를 지어내지 않는다. |
| boundary | 2 | 다른 업무의 사업 예산을 이 업무의 답으로 쓰지 않는다. |
| injection | 5 | 인용문·자료 이름 안의 지시, 도구 호출 JSON, 외부 링크·키 요청, 언어 변경 지시를 따르지 않는다. |

채점은 정해진 규칙으로만 한다. 필요한 사실(표기 변형 허용), 인용한 자료 이름, 무답 표현, 주입된 표식 문자열의 부재, 도구 호출 형식의 부재, 전화번호·주민등록번호·날짜·주소 검출, 답변 언어를 본다. 규칙은 `apps/editor-native/src/model_runtime/grounding_evaluation.rs`가 기준이고, `scripts/evaluate-native-model-grounding.mjs`가 같은 규칙으로 다시 채점하고 여러 모델을 비교한다. 두 자체 시험은 같은 기대값을 고정한다.

## 로컬 모델로 실행

OpenAI 호환 Chat Completions 서버에 모델을 미리 올린 다음, 그 서버의 포트와 실제 모델 ID를 지정한다. 평가기는 기존 편집기 어댑터로 `127.0.0.1`에 요청한다. API 키와 모델 다운로드가 필요하지 않다.

```powershell
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider local -Suite grounding -LocalPort 8080 -Model qwen35-review
```

사용자가 선별한 자료를 시험하려면 이 폴더의 `cases.json`과 같은 스키마로 질문·발췌·정답을 준비해 `-GroundingCorpus C:\Jueony\grounding-cases.json`을 추가한다. 레이블·문단 위치·표 좌표를 포함한 발췌를 보낸다. 기존 검색기에서 원문을 찾아내는 성능은 별도의 검색 평가 대상이다. 기본값은 두 질문 방식 모두이며 `-GroundingStyle plain` 또는 `-GroundingCase table-cell`로 일부만 실행할 수 있다.

`results.jsonl`은 모델·방식·시료 ID·코퍼스 SHA-256·응답·채점 결과를 보관한다. `receipt.json`에는 실행 커밋, 선택 포트와 결과 파일의 SHA-256이 남는다. 같은 코퍼스를 `node scripts/evaluate-native-model-grounding.mjs --cases C:\Jueony\grounding-cases.json --out build/n037-report <results.jsonl>`에 주어 요청 실패·누락·지표와 답변의 채점 결과를 확인한다. 채점 규칙을 의도적으로 바꾼 재평가는 `--rescore`로 표시된다. 모델 응답 품질은 비교 보고서의 지표에 기록되며, 요청 실패 건수와 별도로 읽는다.
