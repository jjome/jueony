# NR-16 모델 수명·문서 편집 Windows 통합 검수

기준 `9d255e6e06766b96e3ba48f92356bef4ff174d3b`에 통합한 제품·테스트 소스는 `2fa1403bc786bd3f5be2091e68e04989efcdc18b`다. 브랜치는 `codex/jueony-parallel-01-tabs`다.

| 반영한 기능 | 원본 근거 |
| --- | --- |
| 수식 속성 `P` 및 요청 시작·취소·기록 승인 검증 | `47e4145c` |
| 모델 요청과 검토 수명 및 토큰 | `a127e5be` |
| `F3` 블록과 `Ctrl+Delete` 구역 경계 보호 | `30c17271` |
| 점 책갈피와 탭별 이동 이력 | `837be192` |
| 네 공급자 DPAPI 저장과 재시작 검증 | `ad84bd07` |

실제 요청 취소 대화상자와 기록 저장 검사는 현재 ModelSession 타이머 ID를 사용한다. DPAPI 재시작 검사는 새 세션에서 요청이 시작되지 않았는지 확인한다. 기관 정책 구현과 공용 진행표는 기준과 동일하다. 드롭·붙여넣기 후보는 이번 통합 대상 밖이다.

## 격리 검증

Windows GNU Rust 1.93.1, 엔진 `51a97fdb577378f1`, 작업 트리의 기존 Cargo 캐시를 사용했다. 일반 최적화 릴리스와 격리 Win32 테스트 바이너리가 빌드됐다.

- 표적 20건이 모두 종료 코드 0이었다. OpenAI·Claude·Gemini·HyperCLOVA X 합성 WinHTTP, 오래된 요청·검토 ID, 실제 취소 대화상자, 승인 뒤 별도 채팅 기록 저장, 네 공급자 DPAPI 저장·거절·재시작을 포함했다.
- 기관 정책 허용·거절·미설정, 폴더 연결 없는 임시 자료 승인, 동일 형식 사본 검사 실패 후 양형식 원본·Undo 보존을 재확인했다.
- 실제 Win32 메뉴 ID와 수식 `P` 키, 양형식 `F3`·구역 보호·저장, 점 책갈피 이름 이동과 탭별 이력, 문서 저장·탭·강제 종료 복구를 확인했다.
- 단일 스레드 전체 오프라인 Cargo는 비활성 데스크톱에서 종료 코드 0이었다. 49개 타깃, 381건 통과, 0건 실패, 27건 기본 제외다. 파일 재시작 검사의 자식 출력 두 줄은 상위 테스트 집계에서 제외했다. 기본 편집기 타깃은 165건 통과 및 18건 제외였다.

합성 키와 임시 프로필만 썼다. 실제 공급자 계정·외부망·물리 입력과 설치본 검수는 미실행이다.

```powershell
cargo build --offline --locked --jobs 2 --release --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --offline --locked --jobs 2 --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native --no-run --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --offline --locked --jobs 2 --release --all-targets --no-fail-fast --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target -- --test-threads=1
```

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `nr-1629-release.log` | `09b4570747f084f647607448019ad2468ce5ff60e79cfe2ce434ac745d975e29` |
| `nr-1629-win32-status.log` | `4bbb1a19e07afdfdcf24f03684315e773ad56309ac3d4e13a8fbb8d1e8a38aeb` |
| `nr-1629-cargo-all.log` | `6cb49d41f190b6fbebc3482b39c16165782c04f1f16d1740bbf9d68b4ca69bb8` |
