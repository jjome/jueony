# NR-19 G129 DOCX 명시 목록 번호 손실 고지

기준 ff812573d3b6a96bac2ac266e7f66f6feb5811e6. DOCX 검토의 일반 손실 설명은 목록이 실제로 있는 경우를 구별하지 않았다. 승인된 DOCX의 직계 본문 문단에서 pPr/numPr/numId의 양수 Word ID를 세어 review JSON의 explicitly_numbered_body_paragraphs와 기존 손실 배열에 표시한다. 앱의 승인 창도 같은 손실 배열을 표시한다. 문단 텍스트는 그대로 옮기고 번호는 생성하지 않는다. numId=0, 스타일에서만 상속된 목록, 표 내 문단은 이 추가 수치에 포함하지 않는다. 일반 번호 손실 고지는 계속 표시한다. 승인 해시는 기존 DOCX 바이트에 묶인다.

합성 DOCX의 직접 1번 목록 Item Alpha와 명시적으로 번호를 끈 Plain Beta를 기존 8b7a9784 CLI로 검토했다. 잘못된 승인 해시는 실패하고 대상이 없었다. 승인 해시에서는 HWPX를 쓰고 XML을 재열어 두 본문이 원순서로 유지되며 번호 문자열이 추가되지 않음을 확인했다. DOCX SHA-256 91691faaf263d4294c27842b663d221feb409a1337aef401402c8a072495068b는 유지됐다. build/g129-loss-ff812573d의 numbered.docx, baseline.log, failure.log와 copy.hwpx에 근거가 있다. baseline.log SHA-256 617a981fee830c5375cb1e4014f0cd6b37013b2e047f8509a659edceca829efb.

후보의 번호 감지 함수는 준비된 roxmltree와 rustc --emit metadata 표적 타입 검사에서 종료 0이었다. reports_only_explicit_nonzero_top_level_list_ids 단위 시험은 등록했고 새 Rust 링크가 보류되어 미실행이다. 기존 CLI 실검사는 변환과 승인 보호의 대조이며 새 표시의 정규 CLI/GUI 실행은 대기다.

## 새 검토 출력의 Windows 표적 재검수

70fe7d0a7의 번호 감지 함수, Reviewed::losses/report 및 기존 표적을 그대로 추출해 기존 Windows GNU roxmltree·serde_json 캐시로 소형 하네스만 링크했다. reports_only_explicit_nonzero_top_level_list_ids가 통과했다. 두 번째 표적은 실제 합성 numbered.docx에서 word/document.xml을 읽어 같은 함수에 전달했다. 결과 JSON의 본문 2개, 명시 번호 1개와 새 번호 손실 고지 문구를 단언했다. 두 표적 모두 통과했다.

작업트리 build/g129-loss-ff812573d의 numbering-review-harness.rs, numbered.xml 및 numbering-review-test.log가 원시 근거다. 재실행은 numbering-review-harness.exe --test-threads=1 --nocapture. 로그 SHA-256 6a677940cc604efdd690dfaae3020b25280bf72f2658aa9a8dc722f333b5c320. 하네스는 합성 XML에서 Reviewed 값을 직접 조립했다. 정규 Reviewed::load, 새 CLI 바이너리와 GUI는 링크하거나 실행하지 않았다.

## 공개 API 호환성 및 실제 로드

Reviewed::losses는 기존 &'static [&'static str]와 일반 고지를 복원했다. 상세 고지는 detailed_losses에서 제공하며 GUI 검토 창과 report만 사용한다. 공개 API 반환 타입과 일반 고지를 단언하도록 목록 표적을 갱신했다.

기존 Windows GNU ZIP·roxmltree·SHA·JSON 캐시에 실제 Reviewed::load와 Word XML 읽기 소스를 포함한 소형 하네스를 링크했다. 기존 합성 numbered.docx ZIP을 실제로 열고 검토 해시, 본문 2개, 번호 1개, 상세 JSON 및 원본 바이트 불변을 확인했다. 갱신한 목록 표적과 실제 로드 표적 모두 통과했다. 하네스와 로그는 build/g129-loss-ff812573d의 numbering-public-api-harness.rs와 numbering-public-api-test.log다. 실행은 numbering-public-api-harness.exe --test-threads=1 --nocapture. 로그 SHA-256 8b63919e3a193aefeadb4d413ec01ec33bb2c98e2b2b007edbe6f505a340143a. 정규 CLI·GUI 전체 링크 및 실제 창 실행은 미실행이다.
