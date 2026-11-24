# 9cfcb7a2 일반 Windows 릴리스 패키지

제품 `9cfcb7a27865c0f25809861bf65ba50786529190`, 트리 `549fbdb3c9db026655463a872a3371fcaf283b46`, 전용 로컬 ref `codex/jueony-package-9cfcb7a2`. 관리 worktree `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`에 제품을 독립 Git 스냅샷으로 만들었다. 제품 파일은 수정하지 않았다. 스냅샷 tar SHA-256은 `c58a0032c2b24136c1de343b18257a6f1f45a9879a268c9143f0b7f7f65dd152`이다.

Windows GNU Rust 1.93.1과 LLVM-MinGW, 기존 오프라인 캐시를 사용했다. 엔진 `14adbbf83c779371`의 255개 패치 이름과 SHA-256이 새 스냅샷과 일치했다. 준비 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`이다. 캐시가 사용하는 기존 절대 엔진 경로를 유지하기 위해 새 스냅샷을 잠시 그 빌드 경로에 배치했다. 기존 검증 소스는 별도 폴더로 보존하고 패키징 후 복귀시켰다. 이전 설치용 패키지는 별도 디렉터리에 그대로 있다.

## 재현

```powershell
cargo build --release --lib --bins --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir <validation-d58>/target
./scripts/Package-NativeEditor.ps1 -ReleaseDirectory <release> -EngineDirectory <pinned-rhwp> -BuildEvidence <build-receipt.json> -RustCopyright <COPYRIGHT-library.html> -Version 0.1.0 -OutputDirectory <package> -IncludeCommandLine -IncludeWorkspaceCommandLine
```

기존 캐시와 독립 스냅샷의 명령, 영수증, 패키지 및 로그는 관리 worktree의 `build/rhwp-wrap/package-9cf`에 있다. 이 범위는 정규 릴리스와 패키징이다. 설치 실행과 기능 표적은 별도 검증이다.

## 작업 17 설치 입력

오프라인 일반 릴리스와 공식 패키징을 각각 한 번 실행해 모두 종료 코드 0이었다. 릴리스는 2분 02초에 끝났다. Cargo는 준비 rhwp 엔진을 재사용하고 변경된 래퍼와 앱을 빌드했다. 패키지에 복사한 세 실행 파일의 SHA-256이 빌드 출력과 일치했다. 기존 스냅샷을 원래 경로로 복귀시키고 두 스냅샷의 Cargo.lock 해시를 대조했다.

설치 입력 디렉터리는 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony/build/rhwp-wrap/package-9cf/package`다. 0.1.0 Windows GNU x64의 패키지 경로이며 설치 대상은 작업 17의 폐기 환경에서 정한다.

| 파일 | SHA-256 |
| --- | --- |
| `jueony-editor-native.exe` | `ba673ef96cbafcfd4847187e7a62ac2bc58ce1e4edc7d6f0b2c302ddeaa8b304` |
| `jueony-doc.exe` | `b2c4f75eac5de82a0de927b7cf72e6649e4b27c0cbea1511cfbf53a520141a48` |
| `jueony-workspace.exe` | `a3c2025ed4d1354dcad269b63bd4c1d9036a7565d7e6a4a04dc814e17c42016c` |
| `package.json` | `b17a0a9aa26748b374ff8bfd1807580b8f7438519a8ae2dc6d348fe03b812d71` |
