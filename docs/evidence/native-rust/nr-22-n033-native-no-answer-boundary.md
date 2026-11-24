# NR-22 N033 · 동일 금액과 무답 경계

기준은 dd2b6e79be4f8e855d78541e0b787e6bb6ecafbe다. [신규 코퍼스 검사](../../../apps/editor-native/tests/native_rag_corpus.rs)는 동일 날짜와 금액을 가진 HWP 구본·HWPX 최신본, 같은 날짜와 다른 항목의 HWPX, XLSX 셀 두 개를 사용한다. 타 업무에도 내용과 파일명이 같은 HWPX를 두고 업무 및 인용 식별자 격리를 양방향으로 대조한다.

신규 질문은 최신본 및 구본 Top1 각각 1/1, 내용 유사 자료만 선택·무관 질문에 같은 금액 포함·요청 조건 누락의 무답 오탐 0/3이었다. XLSX 정확 검색은 현행!B1과 현행!C1의 47000을 반환했고 관계없는 문자열을 반환하지 않았다. XLSX는 질문 순위 평가 대상에서 제외했다.

기존 21개 파일·22문항의 순위는 Top1 15/18, 완전 근거 14/18, 최신본 4/4, 구본 3/3, 무답 오탐 0/4를 기록했다. 제품 검색 점수는 수정하지 않았다.

공식 준비 엔진 14adbbf83c779371 및 패치 SHA-256 255개를 대조하고 엔진 캐시 SHA-256을 확인했다. Windows GNU Rust 1.93.1에서 현재 래퍼와 라이브러리, 코퍼스 시험 바이너리만 오프라인 빌드했다.

    build/nr22-n033-native-boundary/n033.exe --test-threads=1 --nocapture

9건 통과. 로그 build/nr22-n033-native-boundary/test.log · SHA-256 6A62E4F1D39574217544B27F1F2386D8CD0A8DD4D3F7A1F51AF11DE739154D2A.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n033-native-boundary/cargo-target --test native_rag_corpus -- --test-threads=1 --nocapture

실제 계정·외부 호출·모델 응답과 실제 대화상자는 범위 밖이다.
