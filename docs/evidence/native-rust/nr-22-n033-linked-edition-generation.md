# NR-22 N033 · 명시 판본, 날짜 근거 누락과 인용 세대

기준은 9ca6fbeddf83e2c3482edf6821997574a023d311이다. 연결 검색에 동일 발행일과 질문 키워드를 담은 합성 파일 세 개를 추가한다. archive.hwpx는 버전 3이며 마감일을 포함한다. latest.hwp는 버전 2 및 구본 상태를 명시한다. draft.hwpx는 관련 문구가 있지만 날짜 값이 없다.

[검색 계약](../../../apps/editor-native/src/reference_question.rs)은 문서 안의 명시 발행·개정일, 버전과 구본 상태를 읽는다. 파일명과 mtime은 판본 근거로 사용되지 않는다. 문서에 메타데이터가 없으면 키워드 매칭 결과만으로 최신성을 보증할 수 없다. 신규 검사는 최신·과거 요청의 첫 인용, 초안 단독의 질문 검색 무답과 정확 문자열 1건, 원문 갱신 뒤 이전 세대 만료와 구본 인용 유지, 업무 전환 후 읽기 0회를 대조한다.

git diff --check 통과. Windows FreePhysicalMemory는 시작 시 636800 KiB, 재확인 시 425944 KiB였다. 2 GiB 기준 아래이므로 새 링크와 신규 테스트 실행을 보류했다. 신규 결과는 실행 미확정이다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_question_ranks_explicit_editions_and_expires_superseded_generations -- --test-threads=1 --nocapture

제품 점수는 변경하지 않았다. 실제 모델·외부 호출은 범위 밖이다.
