# 35d8c0c0 Windows 표준 릴리스와 설치 키트

제품 `35d8c0c0268be05586946bdc22305e680172037d`, 트리 `1625a9ecbdf23df416751867c437a5bd6123c54d`, ref `codex/jueony-package-35d8c0c0`. 독립 tar SHA-256 `48abb696d6d43e2e69a545f18ddfee08c300e5e3a16906157e82b1ae805445f8`. 변경 경로 180개를 Git 블롭과 대조했다.

공식 엔진 `2d33cc40da36477e`, 256패치. 준비 및 키트 엔진 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`. 27e4b1bc 전용 경로의 기존 Windows GNU 릴리스 캐시를 재사용했다. 엔진 코드 생성을 반복하지 않았다.

- `cargo check --release --all-targets --offline --locked --jobs 1` 종료 0, 1분 10초.
- `cargo build --release --lib --bins --offline --locked --jobs 1` 종료 0, 3분 14초.
- 패키징과 오프라인 키트 생성 종료 0. 새 실행 파일 해시는 빌드·패키지·키트에서 일치했다. 이전 f2e8e6d9 패키지·키트의 실행 파일 세 종과 package.json 해시는 전후 동일했다. 캐시 소스를 복원했다.

시작 전 가용 물리 메모리 6,320,564 KiB. 사용 가능한 링크 전 검사 래퍼가 없었고, 전용 캐시 경로를 명령줄에서 확인하는 관측도 링커를 포착하지 못했다. 본인 링크 직전 2GiB 충족 여부는 미확인이다.

설치 입력은 `build/rhwp-wrap/package-35d8c0c0/offline-kit`, 로그는 상위 디렉터리에 있다. 설치와 기본 스위트는 실행하지 않았다. 630건은 이전 9680bcf6 검증 결과다.

## SHA-256

```text
16d092e1a929806e576803da7ae13fe649e4fe30a261c0887847859fdc7205f6  jueony-editor-native.exe
ca5483df2f29581ad4342b90fa6db97d10453841eb81e769cad19e6f889c896c  jueony-doc.exe
c3a78d25c2af1aab05351abcf5dc1033424204785f849ae0cd083daba6847cb9  jueony-workspace.exe
890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb  package.json
```
