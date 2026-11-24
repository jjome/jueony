# NR-22 N033 · 명시 판본, 날짜 근거 누락과 인용 세대

기준은 9ca6fbeddf83e2c3482edf6821997574a023d311이다. 연결 검색에 동일 발행일과 질문 키워드를 담은 합성 파일 세 개를 추가한다. archive.hwpx는 버전 3이며 마감일을 포함한다. latest.hwp는 버전 2 및 구본 상태를 명시한다. draft.hwpx는 관련 문구가 있지만 날짜 값이 없다.

[검색 계약](../../../apps/editor-native/src/reference_question.rs)은 문서 안의 명시 발행·개정일, 버전과 구본 상태를 읽는다. 파일명과 mtime은 판본 근거로 사용되지 않는다. 문서에 메타데이터가 없으면 키워드 매칭 결과만으로 최신성을 보증할 수 없다. 신규 검사는 최신·과거 요청의 첫 인용, 초안 단독의 질문 검색 무답과 정확 문자열 1건, 원문 갱신 뒤 이전 세대 만료와 구본 인용 유지, 업무 전환 후 읽기 0회를 대조한다.

git diff --check 통과. Windows FreePhysicalMemory는 시작 시 636800 KiB, 재확인 시 425944 KiB였다. 2 GiB 기준 아래이므로 새 링크와 신규 테스트 실행을 보류했다. 신규 결과는 실행 미확정이다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native linked_question_ranks_explicit_editions_and_expires_superseded_generations -- --test-threads=1 --nocapture

제품 점수는 변경하지 않았다. 실제 모델·외부 호출은 범위 밖이다.

## 재개 결과

후보 a240a41378d81e80844bcd5723905d7336c985da에서 신규 검사 한 건만 실행했다. 공식 엔진 14adbbf83c779371의 패치 255개와 캐시 엔진 SHA-256을 대조했다. Windows GNU Rust 1.93.1에서 래퍼, 라이브러리와 독립 검색창 하니스를 순차 실행했다. 직접 rustc 호출은 코드 생성 단위 하나를 사용했다. 단계 시작 가용 메모리는 각각 4262548, 3395576, 2354904 KiB로 2 GiB 이상이었다. 클립보드와 전체 앱은 하니스 범위 밖이다.

    build/nr22-n033-edition-single/n033.exe linked_question_ranks_explicit_editions_and_expires_superseded_generations --test-threads=1 --nocapture

1건 통과, 0건 실패, 0.20초. 본문의 버전 3 및 구본 상태가 각각 최신·과거 요청의 첫 결과를 결정했다. 날짜 없는 초안 단독은 질문 검색 무답이며 정확 검색 한 건이었다. 원문 변경 시 이전 세대는 거절되고 구본 인용은 유지됐다. 업무 전환 후 원본 읽기는 0회였다.

- build/nr22-n033-edition-single/test.log · SHA-256 4842538471D037B195A82CC103098E637BE8B92D9571D8F62CFE2C7F6FC45378
- build/nr22-n033-edition-single/memory.log · SHA-256 7A9A52F9F28B7CAF5C01E29057F7D288921920D84E777955C82467E015F74CC0
