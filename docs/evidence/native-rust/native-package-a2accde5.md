# a2accde5 Windows 정규 오프라인 키트

제품 `a2accde5382a138d81f41c4307088345d85df561`, 트리 `7c03cdb751223854555ef4b1e1d0b0d46bcd8a66`, ref `codex/jueony-package-a2accde5`. tar SHA-256 `f2427a7a9e5a6ab0f7c8544280712bf3ce303194480e3a3bca6ce1ac1a23e1bb`. 변경 경로 226개를 Git 블롭과 대조했다. 35d8c0c0 릴리스가 사용한 27e4b1bc 전용 캐시와 보정된 LLVM-MinGW GNU 링커를 재사용했다.

공식 엔진 `2d33cc40da36477e` 256패치. 준비 원본과 키트 엔진 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`. Windows GNU에서 `cargo check --release --all-targets`는 1분 03초, `cargo build --release --lib --bins`는 2분 47초, 두 명령 모두 `--offline --locked --jobs 1` 및 종료 0. 빌드 전 가용 메모리 6,686,592 KiB.

정규 키트는 `build/rhwp-wrap/package-a2accde5/offline-kit`, 원시 로그와 tar는 상위 경로에 있다. 실행 파일 세 종은 빌드·패키지·키트에서 일치했다. 기존 35d8c0c0 키트와 패키지의 실행 파일 및 매니페스트는 전후 일치했다. 캐시 소스는 원래 기준으로 복원했다. 설치, 앱 실행, 전체 기본 시험을 수행하지 않았다.

```text
d6072e4cc1be0478dba7b89b29c9b239ec6dec2deba937665462d73279b452bb  jueony-editor-native.exe
5cf705a8fa2ff1c462cf93df0926b6848f2f2c051e5a8d8687b4aa5e942a6fe6  jueony-doc.exe
8244dee4ac98c4f32a4e43b280a44ec99d43d59e450b7b91ff88e07682549998  jueony-workspace.exe
7d2f0e5cc6a2d8d0025a79f9e06119efc00c5be5d41adf9d686180cf9de8843e  package.json
```
