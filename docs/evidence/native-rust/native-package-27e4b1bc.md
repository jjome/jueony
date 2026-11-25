# 27e4b1bc Windows 정규 릴리스와 오프라인 설치 키트

제품 `27e4b1bc395f93d413b954927884db9b7e19ce8e`, 트리 `1b741abc49abac690e51fd08c284228f7f60a728`, 전용 ref `codex/jueony-package-27e4b1bc`. 독립 소스 tar SHA-256은 `23c001175467822e973e9ae966bf5760c94e85f86cd13a9839b9b5b661bba7b6`이다.

엔진 `2d33cc40da36477e`, upstream `1a76570e833917d15817415a53c09ad61ab3203f`. 작업 04의 준비 소스 복사본에서 소스 2,117개와 매니페스트를 파일별로 대조했다. 제품 트리와 패치 256개 해시가 일치했다. 패키지가 참조하는 실제 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이다.

Windows GNU Rust 1.93.1, LLVM-MinGW. 별도 캐시에 기존 의존성 산출물을 복사했고 새 엔진의 릴리스 코드 생성은 단일 잡으로 한 번 실행했다. 전용 러너 `cargo.ps1`은 두 명령에 `--offline --locked --jobs 1`과 함께 전용 타깃 디렉터리, `apps/editor-native/Cargo.toml`, `x86_64-pc-windows-gnu`를 설정한다.

- `cargo check --release --all-targets` 종료 0, 2분 23초.
- `cargo build --release --lib --bins` 종료 0, 16분 45초.
- `Package-NativeEditor.ps1`과 `New-NativeEditorOfflineKit.ps1` 종료 0. 빌드·패키지·키트의 실행 파일 해시 일치.

로그와 실행 스크립트는 작업트리의 `build/rhwp-wrap/package-27e4b1bc`, 설치 검수 입력은 그 아래 `offline-kit`에 있다. 255패치 캐시와 기존 5fc25ea0 설치본은 보존했다. 전체 기본 스위트와 설치 실행은 이번 범위에 포함하지 않았다.

## SHA-256

```text
4c0514656cd0c8553c247e59e518e722df84d56cf21a722caf47ef0da52ab670  jueony-editor-native.exe
7b58e919b88faee1f86e49c5b2fb5e54035ee18a904715b4e0a2c4430d1b0e72  jueony-doc.exe
6b6d3ecc2f887c78f52650c63d26eeae39a5a30813535ed181006de8ee7995bc  jueony-workspace.exe
317b6830fdb4bd1b0135902db1bb7784f96776862a27d97999198e693e87b277  package.json
```
