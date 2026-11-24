# NR-22 N033 · 발행일이 같은 판본과 무답 대조

기준 커밋은 336f26e567ff9c9c503aa5828f59b8c91ff5f64b이다. [Windows 코퍼스 테스트](../../../apps/editor-native/tests/native_rag_corpus.rs)에 동일 발행일의 구본·최신본과 최신본 마감일을 다른 항목에 그대로 쓰는 비공식 메모를 추가했다.

| 질문 순위 검사 | 첫 결과 또는 오탐 |
| --- | --- |
| 최신본 요청 | 1/1, 버전 3의 2026-10-24 |
| 구본 요청 | 1/1, 버전 2의 2026-10-17 |
| 근거 문서만 선택 | 1/1, 버전 3 |
| 보조 메모만 선택 / 조항 없음 | 오탐 0/2 |

정확 문자열 검색은 선택한 메모와 최신본에서 같은 날짜를 각각 반환했다. 질문 검색은 메모에 기록된 다른 항목의 날짜를 근거로 채택하지 않았다. 기존 21개 파일·22개 질문의 질문 순위는 Top1 15/18, 완전 근거 14/18, 최신 4/4, 구본 3/3, 무답 오탐 0/4였다. 기존 독립 변형은 6/6을 유지했다.

Windows GNU Rust 1.93.1에서 준비 엔진 51a97fdb577378f1의 패치 254개를 대조하고 오프라인 캐시로 앱 라이브러리 및 코퍼스 테스트를 빌드했다.

    build/nr22-n033-editions/native-rag-corpus.exe --test-threads=1 --nocapture

8건 통과. 실행 로그 build/nr22-n033-editions/test.log 의 SHA-256은 a1f6be2273fe522b761a2f3b187465a49bf6e06c8fa759d931d073cfea872351 이다. 준비 엔진 및 오프라인 Cargo 의존성이 있는 환경에서는 다음 명령으로 재현할 수 있다.

    cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n033-editions/cargo-target --test native_rag_corpus -- --test-threads=1 --nocapture

변경은 합성 회귀 검사와 근거에 한정했다. 비공식이라는 문구 자체를 분류하는 검사와 실제 모델·임베딩·외부 연결은 실행 범위 밖이다.
