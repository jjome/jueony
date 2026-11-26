# NR-21 작업 12 · N029 바탕쪽 한 줄 구조 비교

기준 `1e35f1573ed9fd8ab5838cde5b07d61a009400b9`. 계획의 재편집·대상 좌표 재검증 원칙과 N029 기존 비교 근거를 대조했다. 실제 Agent 승인 경로인 `prepare_master_line`과 `confirm_staged_agent_review`의 전후 패널에는 이전에 구역과 문구만 있었다. 이제 양쪽에 소유 구역, 기준 물리 쪽·본문 문단, 바탕쪽 문구 한 개 또는 없음, 실제 문구를 표시한다. 이 값은 기존 한 줄 추가·변경·삭제 요청에서 이미 지원하는 구조다.

기준 쪽은 요청 시점의 실제 본문 캐럿 투영에서 구한다. 현재 표시 쪽과 캐럿이 일치해야 캡처한다. 기존 편집기 신원·문서 리비전·본문 위치·기존 바탕쪽 문구·원본 검증에 표시 쪽 확인을 승인 전과 적용 직전에 추가했다. 표·열 및 다른 Agent 편집은 그대로다.

```powershell
cargo check --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests --offline --locked -j 1
```

Windows GNU Rust 1.93.1와 LLVM MinGW 오프라인 캐시를 사용했다. 기존 공식 준비 엔진 `ccf528d99a449241`의 257개 패치 해시를 대조한 뒤 전용 작업트리에 복사했다. 매니페스트 SHA-256 `d6dac3baa7e2b64ce44cfecb2e7d0c1f2a60c1c8bc2bb89e804ea3a44d2b9293`. 최초 타입 검사의 시험 전용 Windows HANDLE 누락을 고친 뒤 종료 코드 0이었다. 로그 `build/nr17-restart-2e837f77/n029-master-line-1e35f1573-recheck.log` SHA-256 `d11d1decac865fa63687ac23c8314138d2cc6a3dbb266b54b29d9b9fc9e948b5`.

독립 HWND 표적의 전체 이름은 아래와 같다. 19차의 슬롯이 끝난 뒤 동일 기능 플래그로 한 번 링크하고 각각 `--exact <이름> --ignored --nocapture --test-threads=1`로 실행한다.

- `window::window_model_agent_test::window_agent_bookmark_test::line_numbers_winhttp_test::n029_master_line_approval_structure_hwp`
- `window::window_model_agent_test::window_agent_bookmark_test::line_numbers_winhttp_test::n029_master_line_approval_structure_hwpx`

두 시험은 서로 다른 비활성 UI 스레드에서 합성 원본만 사용한다. 제공자 요청을 시작하지 않고 정규 비교 모달을 거쳐 삭제 전후 구조와 실제 텍스트, 취소와 잘못된 편집기·리비전·쪽의 거절, 승인 뒤 이동에 따른 적용 거절, 사본 재열기와 이웃 구역·원본 보존, 단일 Undo를 검사하도록 작성했다. 19차 링크 대기 때문에 새 GUI 링크와 실제 HWND 실행은 이번 작업에서 하지 않았다.
