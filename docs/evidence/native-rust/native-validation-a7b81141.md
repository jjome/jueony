# a7b81141 Windows 일반 릴리스 전체 타깃

기준 `a7b81141f55beab7a75eb11c9c9d5147ac123ee5`, 트리 `8f75b19453c0cb5c53bcae34277428e2cca90bcf`, 전용 로컬 ref `codex/jueony-validation-a7b81141`.

공식 엔진 `14adbbf83c779371`의 준비 매니페스트와 패치 255개의 SHA-256을 대조했다. 직전 `5fc25ea0`의 manifest 위치와 Cargo 타깃 캐시를 그대로 재사용했다. Windows GNU Rust 1.93.1에서 `cargo check --release --all-targets --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu`를 실행했다. 전용 캐시는 `build/rhwp-wrap/validation-618855bc/target`이다.

종료 0, 1분 40초. Windows 일반 바이너리와 테스트 타깃에 컴파일 오류가 없었다. A023·A008의 일반 승인 경로, G086 진행·최종 결과 분리, N032의 명시적 1회 재계획 및 업무 전환 복구 시험이 포함된 기준이다. R10 대역을 추가로 수정할 필요가 없었다. 이 결과의 범위는 컴파일 검사이며 각 기능의 런타임 재검증은 포함하지 않는다.

원시 로그 `build/rhwp-wrap/validation-a7b81141/check.log`의 SHA-256은 `dc6921204d5d1ae502e6b86e474c5790cf1f5e2d69904ae364f2785bdef94ca3`이다. 전체 스위트, 패키징, 설치는 실행하지 않았다. 기존 키트와 매니페스트 경로는 그대로 두었다.
