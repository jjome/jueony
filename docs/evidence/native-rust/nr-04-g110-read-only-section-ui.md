# NR-04 작업 12 · G110 구역 간 읽기 전용 선택 연결

제품 기준 `785e56e7db22eaac764ed7a4e6148c9e80609ad8`, 선행 읽기 포트 `c650f44e4cbfd995c7c20341fff1ea422f700d30`. 기존 Ctrl+Shift+Home/End에서 정확한 문서 끝점과 앵커가 다른 구역일 때만 검증된 읽기 전용 선택을 생성한다. 동일 구역은 기존 선택 경로를 사용한다. 공개 래퍼가 허용한 문서 버전·앵커·캐럿·표시 쪽의 텍스트와 강조 조각을 저장한다. Ctrl+C는 해당 상태에서만 원본 순서의 텍스트를 사용한다. 화면 갱신은 저장한 조각을 사용하고, 새 선택의 조각을 만들 때는 기존 렌더 트리 캐시를 우선 사용한다.

읽기 전용 표시가 유지되는 동안 일반 편집 범위와 편집 스냅샷은 거절된다. 키와 메뉴에서 문단 단위 수정이 실행되는 것을 차단하고 TSF의 대기 편집은 적용하지 않는다. 기존 편집·잘라내기·붙여넣기·서식 권한 및 동일 구역 범위의 규칙은 그대로다. 일반 화살표는 끝점으로 접고, 클릭·탭 교체·TSF 조합 또는 쪽 탐색은 읽기 전용 선택을 해제한다. 탭 보기 저장에는 캐럿만 전달한다.

```powershell
cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --test body_section_span --offline --locked -j 1 -- --nocapture --test-threads=1
cargo check --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests --offline --locked -j 1
```

두 명령 종료 코드 0. 래퍼 시험 1건 통과. HWP·HWPX 빈 중간 구역과 혼합 Unicode에서 캐시 경로의 정확한 읽기·강조 및 범위 거절을 재확인했다. 기존 Windows GNU Rust 1.93.1, LLVM MinGW와 고정 엔진 `2d33cc40da36477e` 256패치를 재사용했다.

격리 HWND 후보 `native_g110_cross_section_edges_are_read_only`를 타입 검사했다. 합성 양형식에서 정상 키 메시지로 양방향 선택을 만들고 폐기용 메모리 클립보드로 복사·잘라내기·붙여넣기 호출을 대조한다. Delete·서식 입력, 쪽별 강조, 화살표·클릭·탭·합성 TSF에서의 해제와 파일 원본을 검사하도록 작성했다. 새 HWND 링크, 실제 실행, Windows 시스템 클립보드 및 물리 IME는 미검증이다.

| 로컬 로그 (`build/nr17-restart-2e837f77`) | SHA-256 |
| --- | --- |
| `g110-section-cached-wrapper-retest.log` | `93368d013b9ccf5538d49836b91395937a7f23719f70b0e271ecc60799c7964b` |
| `g110-section-ui-exact-check.log` | `bad46aad9e0981a8d51834af2dc87e9d94a5cbbb0d7d18d1f3fd1fa97ca142e1` |
