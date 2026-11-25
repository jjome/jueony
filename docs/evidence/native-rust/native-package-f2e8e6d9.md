# f2e8e6d9 Windows 정규 릴리스와 오프라인 설치 키트

제품 `f2e8e6d9dbdd81259ceb7ce333f8d41419aa8f0a`, 트리 `f014e62a6537a463c2c8af4cfdf44d64dde81699`, ref `codex/jueony-package-f2e8e6d9`. 독립 tar SHA-256 `1e7b57a00c125432ae6b101641e8273e7d1326c87405cd9aa246198ed014b723`. 기존 독립 스냅샷에서 변경 경로 125개를 Git 블롭과 대조했다.

공식 엔진 `2d33cc40da36477e`, 256패치. 실제 준비 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`. Windows GNU Rust 1.93.1에서 같은 27e4b1bc manifest 위치와 릴리스 캐시를 사용했다.

- `cargo check --release --all-targets --offline --locked --jobs 1` 종료 0, 1분. 기존 44ac4fd4 후보 체크와 별개의 정확한 제품 결과다.
- `cargo build --release --lib --bins --offline --locked --jobs 1` 종료 0, 4분 01초. 빌드 시작 전 가용 물리 메모리 6,055,632 KiB. 0.5초 간격으로 탐지된 링크 시작 직전 샘플 최저 2,754,444 KiB, 첫 링크 샘플 최저 2,686,476 KiB.
- 정규 패키지와 오프라인 키트 생성 및 실행 파일 대조 종료 0. 이전 패키지 및 키트의 실행 파일 세 종과 package.json은 검사 전후 동일하다. 독립 패키지 소스를 원래 기준으로 복원했다.

키트는 전용 경로 `build/rhwp-wrap/package-f2e8e6d9/offline-kit`, 원시 로그는 상위 경로에 있다. 기본 테스트 추가 배치, 설치 실행, 외부 연결은 실행하지 않았다.

## SHA-256

```text
62b97158c3e427ee0abf5b8686f1fc935f435635ba31b7b6e000e6dbc9a3c1cd  jueony-editor-native.exe
6e39f242c47529f5a3ff958d9dfedadb4fb14f1f3f8d593fd2f373f60b7af703  jueony-doc.exe
7037affeb7500b3a4d4190ba3d4ebcab64ff70a7601576c3e78cd37dc4882cf0  jueony-workspace.exe
6d5f9cea3cff8120dae95cbc34dc9e58fcb9b2b5a9703b8b301c6263665af8b8  package.json
```
