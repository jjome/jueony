# NR-26 ffd607f4 정규 릴리스와 기본 제품 테스트

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

고정 main은 `ffd607f4c5f0c3fdef3662a8e73973e79cc25bbb`다. 직접 Cargo 실행 로그는 수정 부모 `f1530e184ab95e595d951d418a934117cf3b55b2`의 통합 담당 워크트리에서 확보했다. 작업 17은 로그와 종료 기록을 독립 대조하고 `git diff --exit-code f1530e18 ffd607f4 -- apps/editor-native engine/rhwp-wrap engine/patches fixtures`로 제품·엔진·합성 자료가 동일함을 확인했다. Cargo를 새로 실행하지 않았다.

## 직접 Cargo 결과

| 검사 | 결과 | 고정 로그 SHA-256 |
| --- | --- | --- |
| 기본 기능 정규 Windows Cargo 릴리스 | 종료 코드 0. 편집기 경고 18개. | `518d30a1b4e066f66c73415b2365df48c799f6ee23445c37df9cfe7cf08842c4` |
| 기본 기능 `cargo test --release --all-targets --no-fail-fast -- --test-threads=1` | Cargo 종료 코드 0. 47개 타깃에서 367건 통과, 실패 0건, 기본 제외 26건. | `729758a80b1b234e9d8a8b5675e6950fe48e7152ddd448c467c9068648e90900` |

두 실행은 `--offline --locked --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml` 환경에서 수행됐다. 최초 실행은 기존 릴리스 EXE 삭제에 실패해 종료 코드 101이었다. 재링크 후의 빌드·테스트 로그와 각 종료 코드 0 기록을 사용했다. 최초 집계가 하위 요약 두 개를 포함했으며, Cargo 타깃별 마지막 요약을 사용해 정정했다. 수정된 Win32 매크로 검사는 기본 제품 테스트에서 실제로 실행되며, 전용 자식 프로세스의 정상 종료를 검사한다.

원본 로그는 `ecc9/jueony/build/rhwp-wrap/shutdown-fixed-*`에서 읽었다. 작업 17의 바이트 검증 복사본과 해시 목록은 `build/task17/ffd607f4-cargo-evidence/results.json`에 있다.

## 유지한 기본 제외 범위

기본 제외 26건은 라이브러리 5건, 문서 CLI 1건, 편집기 18건, PDF 통합 테스트 2건이다. 대화형 또는 비활성 Windows 데스크톱, 로컬 Poppler와 합성 PDF, 파일 링크·정션 권한, 전용 자식 진입점이 포함된다. 기본 빌드에서 조건부로 컴파일되지 않는 기능 검사는 이 26건의 집계에서 별도로 취급한다. 이번 증거 수집은 기존 별도 격리 결과를 기본 제품 테스트로 환산하지 않는다. [이전 독립 Win32 및 정규 릴리스](nr-26-1e233aa2-bullet-memo-release.md)

## 최종 출시 판정

**보류.** 한글 2024 설치·활성화와 동일 글꼴, 사용자 세션의 실제 두벌식·화면 읽기, 승인된 실제 계정·모델과 기관 망·서식·ACL·MCP, 물리 프린터·드라이버·용지, 최종 배포 패키지의 오프라인 클린 Windows 확인은 `NOT_RUN`이다. [환경별 준비 조건과 대조 항목](nr-26-69bee461-memo-view-release.md#최종-출시-판정)
