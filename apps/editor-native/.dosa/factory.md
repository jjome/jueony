# 문서 엔진 공급자 선택

이 문서는 `apps/editor-native/src/factory.rs`와 대응한다. `give`는 초기 `main` 빌드에서 rhwp-wrap 문서 엔진 어댑터를 반환한다. host는 이 값을 문서 편집 서비스 생성자에 주입한다. [host](host.md) · [문서 엔진 어댑터](adapters/rhwp_wrap.md)

## 자기 계약과 사용 계약

`give`는 현재 빌드의 단일 문서 어댑터를 사용 가능한 값으로 제공한다. 첫 어댑터는 별도로 열어야 하는 외부 자원을 갖지 않는다.

## 로컬 IPR

선택된 어댑터를 준비해 반환한다. 공급자가 늘어날 때 설정별 선택과 준비 실패를 이 경로에서 다룬다. [구현](../src/factory.rs)
