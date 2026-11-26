# NR-04 작업 12 · G110 본문 문단 경계 읽기

기준 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`. `BodySelection::between_paragraphs`와 `span`은 구역이 다른 끝점을 거절한다. 조판 조각과 붙여넣기의 범위 검증에도 같은 제약이 있다. 전체 다중 구역 선택을 이 타입의 편집·Undo 계약에 섞지 않았다.

같은 구역 안에서 여러 본문 문단을 선택하고 복사하면, 기존 화면 강조가 검증하는 것과 같은 원본 문단 조각에서 일반 텍스트를 읽는다. 문단 경계는 CRLF로 이어 빈 문단과 원본 글자 순서를 보존한다. 다중 구역 문서에서도 선택의 두 끝이 같은 구역이면 이 경로를 사용한다. 기존 Ctrl+Shift+Home/End 처리, 편집·잘라내기 권한, 다른 스토리, Ctrl+T, 메뉴 및 고정 엔진 패치에는 변경이 없다.

Windows GNU Rust 1.93.1, 기존 LLVM MinGW와 준비 엔진 `2d33cc40da36477e`(256패치), 작업트리 전용 오프라인 캐시를 사용했다.

```powershell
cargo check --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --offline --locked -j 1
cargo test --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --offline --locked -j 1 body_paste::tests -- --nocapture --test-threads=1
```

두 명령 종료 코드 0. 라이브러리 표적 2통과·0실패·232필터링. 합성 HWP·HWPX 단일/다중 구역 파일에서 동일 구역의 예상 본문 `한\r\n\r\n끝`과 화면 강조 조각의 UTF-16 길이를 대조했다. UTF-8 중간 바이트와 구역을 넘는 범위는 읽기와 조판 양쪽에서 거절됐고 디스크 원본은 동일했다. 기존 역방향 붙여넣기 Undo/Redo도 통과했다. 선행 두 시험은 각각 시료의 구역 나누기 위치와 과거 리비전 인코딩 때문에 실패했고 시료를 수정해 재실행했다. Win32의 실제 클립보드 실행과 새 GUI 링크는 수행하지 않았다.

| 로컬 로그 (`build/nr17-restart-2e837f77`) | SHA-256 |
| --- | --- |
| `g110-span-read-check.log` | `c00d89798404a115655e3425f2ec3ee58d93af2b65d84389df7512061d290bd6` |
| `g110-span-read-final.log` | `5b948fb4b9dae5162eff09b48c735df0bd1dca49c03762bb7832fbb09c46a34e` |
