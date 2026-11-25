# 5fc25ea0 Windows 정규 릴리스와 오프라인 설치 키트

제품 `5fc25ea0a6cd18f0a3526c350234d4faf8925bfa`, 트리 `26fe808a2b3f9f41c9668f86df6dc80d57a8fb8d`, 로컬 ref `codex/jueony-package-5fc25ea0`. 스냅샷 `product.tar`의 SHA-256은 `4111007da3c3c6b10c88b3b3d26e9e8ae6f78aff873ba002bf76bd48ade2c38a`다.

Windows GNU Rust 1.93.1과 LLVM-MinGW, 공식 준비 엔진 `14adbbf83c779371`을 사용했다. 준비 매니페스트와 현재 소스의 패치 255개 해시를 대조했다. 기존 `3c8f6ff5` 검증의 manifest 경로와 타깃 디렉터리를 유지했고, 정규 빌드는 기존 rhwp 산출물을 재사용했다.

- `cargo check --release --all-targets --offline --locked --jobs 1` 종료 0, 1분 37초.
- `cargo build --release --lib --bins --offline --locked --jobs 1` 종료 0, 3분 56초.
- `Package-NativeEditor.ps1`로 CLI 두 종을 포함한 0.1.0 패키지를 만들고 `New-NativeEditorOfflineKit.ps1`로 설치 키트를 만들었다. 빌드 출력, 패키지, 키트에 들어간 실행 파일 세 종의 해시가 일치했다.

두 Cargo 명령은 `apps/editor-native/Cargo.toml`, `x86_64-pc-windows-gnu`, `build/rhwp-wrap/validation-618855bc/target`을 사용했다. 재현 명령과 로그는 작업트리의 `build/rhwp-wrap/package-5fc25ea0`에 있다. 작업 17의 설치 입력은 그 아래 `offline-kit`이며 설치 스크립트는 `Install-NativeEditorPortable.ps1`이다. 설치, 기본 스위트 재실행, 실제 공급자 사용은 수행하지 않았다. 기존 9cfcb7a2 패키지는 별도 경로에 있다.

## SHA-256

```text
c0feefc04080dcc83dbe9e28630bc591499348bc22e9853eb5c8af8c2b670324  jueony-editor-native.exe
006026cfe6e1d449065ae8bd994e5aa7935a665921fe9a9c1b2511ac8926b312  jueony-doc.exe
be252a52256ca38859843596db1abd2d87a271245d1aa136db855ccf906a18f8  jueony-workspace.exe
e2610074d626e12f890e0e073ff9eebcfe595c490451222f787cd571d78ba5c4  package.json
```
