# NR-04 작업 12 · G110 본문 문서 경계 선택

기준 `4a9c0fdbcff8ed39c5dc4e306d5d6b19405e0921`. 기존 Shift+Home/End는 시각 줄 경계에 연결돼 있었고 Ctrl+Shift+Home/End에는 본문 문서 경계 선택이 없었다.

Ctrl+Shift+Home/End는 단일 구역의 실제 첫·마지막 본문 문단의 시작·끝을 사용한다. 래퍼에서 주소와 UTF-8 끝점을 확정하며, 지원하지 않는 끝점은 건너뛰지 않는다. 기존 방향 선택 모델과 대상 쪽 표시를 사용한다. 다른 구역이나 중간의 지원 불가 문단을 지나는 전체 본문 범위는 기존 검증 경계에 따르고, 별도 story와 객체 편집은 이번 범위에 포함하지 않았다. 고정 엔진 패치는 변경하지 않았다.

#17 종료 확인 후 단일 오프라인 링크를 실행했다. 시작 가용 메모리 4,421,988,352바이트, 활성 링커 0개. Windows GNU Rust 1.93.1, LLVM MinGW, 256패치 엔진 `2d33cc40da36477e`와 작업트리 기존 오프라인 캐시를 사용했다.

```powershell
cargo check --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests --offline --locked -j 1
cargo test --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --offline --locked -j 1 native_g110_shift_line_edges_preserve_body_selection_and_sources -- --nocapture --test-threads=1
```

두 명령 종료 코드 0. HWND 표적 1통과·0실패·787필터링. 합성 HWP/HWPX 각 두 쪽에서 뒤쪽 문단의 한글·이모지 캐럿을 기준으로 Ctrl+Shift+Home 역방향 선택, 앞쪽에서 Ctrl+Shift+End로 원래 앵커를 유지한 정방향 선택, 반복 End, 파일 모달 차단, 표시 쪽·리비전·디스크 바이트 보존을 확인했다. 같은 표적의 기존 Shift+Home/End TSF·그리기 실패·Undo·셀·자동 줄바꿈 검증도 통과했다. 실제 한글 설치, 물리 키보드·IME, 전체 앱 스위트는 미실행이다.

| 로컬 로그 (`build/nr17-restart-2e837f77`) | SHA-256 |
| --- | --- |
| `g110-doc-edges-check.log` | `e361e9e6d8f1171cd9fe375f99b8db798760ab0e822beab5e38d2913fa1f2d7a` |
| `g110-doc-edges-hwnd.log` | `d716c96ec8439497d5aa814056990c5431706bc0b733774e75cf4ab33b00a380` |
