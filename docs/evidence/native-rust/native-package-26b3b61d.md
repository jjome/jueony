# 26b3b61d Windows 정규 오프라인 키트

제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 트리 `2993409c3cdc53db288688ec3f8b48034e69333f`, ref `codex/jueony-package-26b3b61d`. tar SHA-256 `27097b2015e8999a01758f0b603311bb847ae3e25109504e6eedeae1b271aa72`. 기존 캐시의 소스 위치에 임시 변경을 적용한 후 변경 경로 243개를 Git 블롭과 대조하고 작업 뒤 복원했다.

공식 256패치 엔진 `2d33cc40da36477e`, 준비 원본 및 키트 엔진 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`. a2accde5 릴리스에서 사용한 Windows GNU 캐시와 LLVM-MinGW 링커를 재사용했다.

`cargo check --release --all-targets`는 53.60초, `cargo build --release --lib --bins`는 2분 42초였으며 두 명령 모두 `--offline --locked --jobs 1`, 종료 0. 빌드 전 가용 물리 메모리 6,677,664 KiB.

키트는 `build/rhwp-wrap/package-26b3b61d/offline-kit`, 원시 로그와 tar는 상위 경로에 있다. 새 실행 파일 세 종의 해시가 빌드·패키지·키트에서 일치했다. 이전 a2accde5 패키지와 키트의 실행 파일 및 매니페스트 해시는 전후 일치했다. 전체 테스트·앱 실행·설치는 미실행이다.

```text
d44455ac601c85703b39251dd6f2cbd2eb4f56c53576d45490877ecb44e0e2d2  jueony-editor-native.exe
f0a2df7d1b5f902cd3154684385a0fca2a70e1d7d8fdfadd5b8e4f3df255307b  jueony-doc.exe
c581e04962550c1e81e4a8113e968770f9fa31af04fd5d2aa2ca0f51d0e36674  jueony-workspace.exe
4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00  package.json
```
