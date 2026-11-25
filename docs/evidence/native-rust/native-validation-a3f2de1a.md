# a3f2de1a Windows 릴리스 전체 타깃 검사

정확한 기준 `a3f2de1a0373295c23726eb32a7b238c345e83f3`, 트리 `0084c6d447498a1f9b80869c55ebd2d715496c1c`, 전용 로컬 ref `codex/jueony-validation-a3f2de1a`.

Windows GNU Rust 1.93.1에서 `cargo check --release --all-targets --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu`를 실행했다. 기존 `build/rhwp-wrap/validation-618855bc/target`과 공식 엔진 `14adbbf83c779371`을 재사용했다. 엔진 매니페스트와 패치 255개 이름 및 SHA-256이 일치했다.

종료 0, 1분 22초. 쪽 범위, A050/A037, 매크로 두 줄, 새 Win32 및 R10 시험을 포함한 기준에서 일반·시험 타깃 모두 컴파일 오류가 없었다. 기능 실행, 전체 기본 테스트, 패키징 및 설치는 실행하지 않았다. 기존 키트와 매니페스트를 보존했다.

`build/rhwp-wrap/validation-a3f2de1a/check.log` SHA-256은 `4fc7e8bdbb5ebec0d8369cc9a6b06a0a3f2cb198970a97776c2f96337734456e`다.
