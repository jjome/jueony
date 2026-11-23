# Jueony Rust 라이브러리 공개 경계

이 문서는 `apps/editor-native/src/lib.rs`와 대응한다. 앱과 도구에는 Jueony 파사드와 문서 편집 요청·결과 타입을 내보낸다. [파사드](jueony.md)

## 자기 계약과 사용 계약

공개 사용처는 `open()`과 `Jueony`, 문서의 버전·형식·범위·오류를 사용한다. `jueony.rs`, `model.rs`, `contracts.rs`가 공개 이름의 의미를 제공한다.

## 로컬 IPR

호출자에 필요한 이름을 골라 공개하고 문서 서비스의 조립은 비공개 모듈에서 연결한다. [공개 이름](../src/lib.rs)
