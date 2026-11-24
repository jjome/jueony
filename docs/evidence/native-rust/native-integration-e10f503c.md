# 문단 단색 배경·예약 글상자 정렬값·책갈피 이름 변경 통합

기준은 `a6d1a683`, 제품은 `e10f503ceffd0db76d99e600cd362171b3807c2b`다. 문단 단색 배경 `71654fc0`, 예약 글상자 정렬 손실 거절 `586a9598`, A019 합성 wire `f89d6efc`를 결합했다. 빈 구역 삭제 1593과 문단 단색 배경 1612를 유지했다.

보관 상태였던 복구 worktree를 원위치에 복원해 `codex/jueony-integration-0009`에서 통합했다. 이전 고정 소스 사본 `integration-2209-source`에 `150aba6b`에서 새 통합 SHA까지의 바이너리 포함 Git 패치를 적용하고 역방향 검사를 했다. 바뀐 제품·엔진·픽스처 경로 60개의 Git 정규화 해시가 통합 트리와 일치했다.

## 검증 명령

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 로컬 캐시를 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --release --all-targets --no-fail-fast --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target -- --test-threads=1
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

기능 플래그의 앱 테스트 바이너리에서 비활성 데스크톱과 필터별 임시 프로필을 사용했다. 각 필터에 `--nocapture --test-threads=1`을 전달하고 기본 제외 시험에는 `--ignored`를 붙였다.

| 표적 | 범위 |
| --- | --- |
| `native_paragraph_solid_fill_preserves_selection_and_neighbor_in_both_formats` | 실제 HWND 그리기, 대상 문단 색과 이웃 문단 속성, 잘못된 값·stale·취소, Undo와 양형식 원본 보존 |
| `reserved_textbox_alignment_save_as_refuses_loss_without_creating_a_copy`, `loss_notice_explains_the_rejection_and_same_format_save_as_works`, 출시 CLI `convert` | 예약 정렬값의 HWPX 교차 저장 거절 및 같은 형식 HWP 원본·사본 바이트, 기존 손실 안내 |
| `native_openai_bookmark_rename_loopback`, `native_openai_bookmark_release_menu`, N045 | A019의 합성 로컬 이름 변경과 A018 출시 진입, 승인·취소·전송 정책·원본 보호 |
| 실제 G117 잘라내기, 빈 구역 삭제, 글상자 모달·재실행, 질문 검색, 메뉴 ID | 기존 양형식 사용자 진입점 회귀 |
| `native_rag_corpus`, 엔진 `paragraph_solid_fill_round_trips_without_mutating_shared_fills` 및 `reserved_hwp_textbox_alignment_rejects_only_cross_format_save` | 기존 수량 질문 지표, 공유 BorderFill 독립, 도메인 정렬 보존 |

A019 외부 제품 메뉴나 실서비스 호출은 실행 범위에 없다. 실제 사용자 프로필·키·문서, 물리 IME와 실제 기관 정책을 사용하지 않았다. 글상자 예약값 Win32 시험은 편집기의 사본 저장 포트를 호출하며, 별도의 기존 시험에서 손실 안내 창을 확인한다.

일반 릴리스와 격리 Win32 13개 표적이 모두 종료 코드 0이었다. 예약값 교차 변환은 실제 출시 CLI에서 종료 코드 1과 `Document(ContentLoss)`를 반환하고 대상 HWPX를 만들지 않았다. 같은 형식 사본과 입력 해시는 일치했다. 출시 EXE에는 A018 메뉴 문구가 있으며 A019 전용 합성 wire 설명문은 없었다.

전체 오프라인 Cargo는 57개 상위 타깃에서 433건 통과, 0건 실패, 28건 기본 제외로 종료 코드 0이었다. 별도 엔진 릴리스의 BorderFill·예약 정렬값 2건도 통과했다. `native_rag_corpus`를 `--nocapture --test-threads=1`로 다시 실행한 7건의 지표는 정답 문서 Top 1 15/18, 회수 17/18, 완전 근거 14/18, 무답 오탐 0/4였다. 수량 표적은 Top 1·근거 2/2, 무답 오탐 0/2, 무관 숫자 코드 인용 0이었다.

검증 로그는 복구 worktree의 `build/rhwp-wrap/integration-0009-evidence`에 보존했다.

| 로그 | SHA-256 |
| --- | --- |
| `integration-0009-release.log` | `f25835f99843f28000f053533b4c907aa8c06f2262cc4329befcad0b1152b225` |
| `integration-0009-cli.log` | `f9cd7d79506d252d79056a2f527cad24b5d89282cfb5d5bb9e0cc5b8d7783bd7` |
| `integration-0009-release-feature-gates.log` | `a8f957b94c0e7ec7e9bc2d244265641be3fd1150df2ddad670f2874e1244e43b` |
| `integration-0009-win32-status.log` | `d6cb15b7c08d45b94ceaf58a36c26ddf77299a2b818770ffd2c8f4056b205e7d` |
| `integration-0009-featured.log` | `4c94b941e153e92b13c38bb80d457693484b26f4366fdf3cbec026bbdedc3ef8` |
| `integration-0009-cargo-all.log` | `31b0c949958699d61e0b8cf00164995aac9623b37ff533e43e7557509279afe5` |
| `integration-0009-metrics.log` | `9041bba2956959f3a9716682b67e5c95828a845ac7b7b44de38b29da04c641d8` |
| `integration-0009-wrapper.log` | `c75abbd1e70df74c7a7da32921479069528c512fbbf7ba8e65ffa9b99fecb3e0` |
