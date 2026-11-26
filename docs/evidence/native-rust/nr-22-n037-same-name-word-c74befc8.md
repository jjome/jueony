# NR-22 N037 동명 Word 참고 자료의 승인 발췌

기준 `c74befc8a`. 업무 A와 B에 별도 폴더를 연결하고 같은 이름의 합성 `budget.docx`를 둔다. 승인처럼 보이는 문구는 두 자료의 선택 범위 바깥에 둔다. 업무 B에서 발급한 승인을 업무 A에서 거절하는지 검사한 뒤, 업무 A의 첫 문단에서 선택한 발췌만 실제 `WordReference::consume_approval`과 `OpenAiCompatibleLoopback::generate`로 전송한다. 로컬 서버가 사용자 질문과 별도 인용 데이터 한 건, 정확한 파일명·문단·UTF-8 바이트 범위, 도구 필드 및 자격증명 헤더의 부재를 대조한다. 양쪽 원본 바이트도 비교한다.

기존 33차 라이브러리 EXE의 기록 지문 `962efb8ca210d90fdb9058abb2633b7f4fd9060f716cd290f7e5748f305e46b8`을 확인했다. 기존 루프백 승인 발췌 및 Word 정확 범위 대조군 두 건이 각각 0.23초, 0.09초에 통과했다. 신규 소형 링크 시 현재 공유 캐시의 `rhwp` 메타데이터 해시가 편집기 RLIB의 기대값과 달라 해당 실행 파일은 만들어지지 않았다. 같은 캐시로 시도한 후보 메타데이터 검사도 `rhwp_wrap`을 불러오지 못했다. 41차와의 경합을 피하기 위해 의존성 재빌드는 시작하지 않았다. 원시 기록은 `build/rhwp-wrap/n037-name-c74befc8/controls.log`, `trace.log`, `typecheck.log`다.

새 시험은 다음 순번의 일치하는 캐시 또는 라이브러리 시험 EXE에서 아래 정확 필터로 실행한다. 합성 로컬 리스너만 사용한다. 제품 승인·도구 정책은 그대로다.

```powershell
& $libTests --exact model_runtime::tests::same_name_word_reference_sends_only_the_approved_workspace_excerpt --include-ignored --nocapture --test-threads=1
```
