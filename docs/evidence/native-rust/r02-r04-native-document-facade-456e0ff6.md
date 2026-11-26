# R02/R04 네이티브 문서 공개 경계

기준 `456e0ff63f6370e1b78bf8cc48c7e26b59462978`. 문서 열기·인코딩·페이지 레이아웃을 외부 소비자 경계로 선정했다. 소비자는 `Jueony`, `DocumentVersion`, `DocumentFormat`, `PageLayout`, `DocumentError`를 앱 facade에서 가져온다. 기존 래퍼 값 타입의 의도된 재노출을 유지한다. 선택한 포트에서 엔진 구현 핸들이 외부로 노출되는 결함은 찾지 않았다.

[외부 소비자 fixture](r02-r04-document-facade-probe.rs)를 현재 편집기와 래퍼 소스의 Windows GNU `rustc --emit metadata` 결과에 연결했다. 정상 소비자는 페이지 조회와 HWPX 인코딩·재열기 코드의 타입 검사를 통과했다. 같은 소비자가 `picture_document`로 래퍼 문서 핸들을 꺼내려 하면 `E0624`, 앱 facade에서 `DocumentCore`를 가져오려 하면 `E0432`로 실패했다. 로컬 재현 스크립트는 `build/r02-facade-456e0ff6/metadata.ps1`, `metadata.log` SHA-256은 `3b720d9f44a2a480aab369de2a52130cf39eb48f26a7dc4c85ff722aafeca66`이다.

`pwsh -NoProfile -File scripts/test-native-prepared-engine.ps1 -Cargo <고정 Cargo> -PreparedManifest build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json -OutputDirectory build/r02-facade-456e0ff6/fixture`를 실행했다. 정상 제품 메타데이터와 로컬 래퍼 전용 fixture가 통과했다. 별칭 `engine`으로 `rhwp`를 추가한 일반·빌드·개발·대상별 일반·대상별 빌드의 다섯 신규 범위와 기존 대상별 개발 범위를 모두 기존 탐지기가 거절했다. 준비본 변조 검사도 통과했다. `fixture.log` SHA-256 `5f2a7f3d532a0f40a713cb7cb00b376e5d0d0f00363a694a333f54af8f25510a`.

고정 준비본의 엔진 패치는 그대로 사용했다. 전체 공개 API의 전이 타입 추적과 런타임 행위 검증은 이번 범위 밖이다. 엔진 소스 변경, GUI 링크와 네트워크는 수행하지 않았다.
