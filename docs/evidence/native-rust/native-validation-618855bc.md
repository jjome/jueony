# 누적 Windows 검증 · 618855bc

정확한 소스 `618855bc452616c4fe9d2a16326cc863344f6d2e`, 트리 `da77195131dfe6c5ffb67430ff3d20046c02f0c7`, 로컬 ref `codex/jueony-validation-618855bc`. 사라진 전용 worktree 경로에 같은 기준의 독립 체크아웃을 복구했다.

Windows GNU Rust 1.93.1과 LLVM-MinGW를 사용했다. 준비 엔진은 `14adbbf83c779371`이며 저장소의 패치 255개 이름과 SHA-256을 준비 매니페스트와 대조했다. 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`이다. 기존 타깃 캐시를 전용 경로에 복사했다. 이전 검증의 타깃 디렉터리는 worktree와 함께 사라졌으며, 복사한 캐시에서도 일부 크레이트의 릴리스 체크 메타데이터를 다시 생성했다.

```powershell
cargo check --release --all-targets --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir <전용검증경로>/target
```

실행 스크립트 및 원시 로그는 worktree의 `build/rhwp-wrap/validation-618855bc`에 있다. 이전 `9cfcb7a` 정규 설치와 별개의 소스 검증이며 패키징을 반복하지 않았다.

기준의 전체 타깃 체크는 종료 101이었다. R10 테스트 대역의 `MasterLineAgentReview` 누락으로 `model_job.rs:22:51`, `model_job.rs:42:45`, `model_session.rs:42:45`에서 E0425가 발생했다. 테스트 전용 후보 `3c8f6ff51a02b08265f8a7cffc5d5f96c4012fa8`는 R10이 생성하지 않는 A045 승인 타입을 빈 enum으로 공급한다. 제품 코드 및 테스트 단언은 그대로다. 같은 전체 타깃 체크는 종료 0, 21.09초였다. 전후 로그는 `check.log`와 `fixed-check.log`다.

기본 스위트는 같은 테스트 후보에서 `cargo test --release --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu -- --test-threads=1`로 실행했다. 전용 타깃과 폐기용 프로필을 사용했다. 종료 0, 결과 요약 73개, 573건 통과, 실패 0, 기본 제외 30건. 릴리스 컴파일은 37분 40초였다. 기본 제외에는 실제 대화형 Win32·사설 데스크톱, 재분석 지점 권한, PDF 도구와 N001/N002/G127 별도 자료 및 자식 프로세스 전용 보조가 포함된다. `native-isolated-desktop-tests`와 `model-loopback-tests` 기능은 켜지 않았다.

원시 로그 `test.log`의 SHA-256은 `6b4eef0d4ee579e037783589f145dc0e5b07e55e47683646b4f1c078e467813a`이다. 공유 main에는 `15ef4999`의 별도 보정이 있어 이 브랜치의 테스트 변경을 중복 합류할 필요가 없다. 이 기록의 런타임 결과는 정확히 `3c8f6ff5`에서 실행한 결과다.
