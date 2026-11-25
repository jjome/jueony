# 670c664d Windows 정규 키트와 기본 GUI 하니스

정확 제품 `670c664dbbe78719bcd5e4d6d61ee5d6a586b76f`, 트리 `ed377c719df4a91c35f3177124a1d54012325273`, tar SHA-256 `6ad28e15c1e8cf953435cf470c5c81b2524ebd4984e1f7993e7b8b6659c07957`. 변경 경로 472개 Git 블롭을 대조했다. Windows GNU 256패치 엔진 `2d33cc40da36477e`의 기존 캐시와 `--offline --locked --jobs 1`을 사용했다.

릴리스 전체 타깃 검사, 정규 lib/bins 빌드, 키트 생성 모두 종료 0. 기존·새 키트를 대조하고 캐시 소스를 복원했다. 키트는 `build/rhwp-wrap/package-670c664d/offline-kit`이다.

`cargo test --release --bin jueony-editor-native basic_list_create::`를 직렬 실행해 A012 번호와 A014 글머리표 승인 **2건 통과, 실패·제외 0건, 종료 0**. 같은 기본 GUI 시험 EXE를 폐기 프로필에서 추가 링크 없이 `--test-threads=1`로 실행했다. **250건 통과, 실패 0건, 기본 제외 21건, 종료 0, 52.28초**. 전체 Cargo 통합 스위트 및 설치 검수는 미실행이다. 원시 로그는 키트 상위 경로의 `targeted.log`, `bin-default.log`다.
Harness SHA-256: e809c5dc6a2fc1628d747b71a8ed5824b5b655224a48a19a1c3ab1b69be1161e.
```text
7bf9960e8c9167309ffe85a5a33d5ec63cba605125bc39f45243c92058223555  jueony-editor-native.exe
148d95947898ba29bf0466867fb59309e5e404b056deda7e58e16fc803cf832e  jueony-doc.exe
ac218c087e796c72cebe68c24b40891b6e83bd9977e32eaba818626d8cc3f615  jueony-workspace.exe
65842cfab4e6328eca5d8d5d444c0986e751ebad69e53403b2dbeeb113e88606  package.json
```
