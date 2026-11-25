# NR-17 / NR-21 승인된 AI 본문 편집의 업무 이력

기준은 로컬 `2b7e0ed3f0d0ce7b2464f8060b1d48e7ff908d82`다. 정상 편집기의 확인 대기열에서 `PendingDocumentEdit::ReplaceBody`를 소비하는 경로를 연결했다. 이 경로는 공급자 본문 도구 및 확인된 본문 후보 적용을 포함한다.

- 확인 응답 이후 업무 루트 소유권과 보호 정책을 검증하고, 바인딩한 원본이 그대로인지 읽기 전용 핸들을 유지한 채 확인한다. 기존 편집 트랜잭션이 승인 개정, 범위, 같은 형식 사전 검사, 적용 직전 보호 정책과 렌더를 검증한다.
- 변경 전과 후는 실제 인메모리 개정에서 같은 바인딩 형식으로 인코딩한다. 기존 일반 저장의 영구 문서 ID를 유지한다. 디스크 바인딩만 있는 문서는 적용 성공 후 이력을 게시하기 전에 ID를 등록한다. 이 경우 Git 게시가 실패해도 이미 등록한 ID는 유지된다.
- 사건 이름은 `ai-<20자리 Unix 밀리초>-<32자리 소문자 GUID>`다. 하나의 Git 트리와 원자적 단일 ref에 두 바이트를 게시한다. 기존 `read_version`은 적용 후를 읽고 새 `read_before_version`은 같은 사건의 적용 전을 읽는다. 기존 저장 버전의 적용 전 조회는 `None`이다.
- 취소, 적용 실패, 변경 없음은 Git ref와 문서 ID를 등록하지 않는다. 성공한 편집은 일반 저장 전까지 dirty 상태를 유지한다. 이력 게시가 실패하면 적용 결과를 유지하고 별도의 사용자 안내를 표시한다.

## 재현

```powershell
cargo check --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --lib automatic_history::tests -- --test-threads=1
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native preview::tests::approved_agent_body_review_publishes_one_workspace_event -- --exact --test-threads=1
```

업무 밖 또는 미바인딩 본문 제안은 이전 편집 흐름을 사용한다. 별도 구조 편집 검토 명령, 설치판의 실제 HWND 클릭, 외부 모델 연결, 비교 창 표시는 이 단위의 검증 범위 밖이다.

Windows GNU 제품 테스트 하니스에서 HWP/HWPX 두 형식의 대기열 취소, 승인, 재사용 거절, 원본 바이트 유지, 미저장 상태, 영구 ID당 이벤트 한 개를 확인했다. 같은 EXE를 빈 PATH에서 실행한 이번 표적과 G067·G068이 각각 통과했다. 제품 라이브러리 표적은 두 형식에서 두 스냅샷의 정확한 바이트, 승인 직전 보호 전환, 렌더 실패 원복, 오래된 개정 거절, 기록 실패 뒤 편집 유지, Undo와 일반 저장 회귀를 확인했다.

| 로컬 산출물 | SHA-256 |
| --- | --- |
| `build/nr17-agent-history/product-check.log` | `85e6cc781bb214672ae015582da4d50f4d5c97e2a06ac134856373b2c3bfb824` |
| `build/nr17-agent-history/history-tests.log` | `d6ab7ceaf0c27fb5f596428fd1278e4583d1d15bd9e8ec8054dacfff1a12a549` |
| `build/nr17-agent-history/product-approval.log` | `ba90a73e1190b1e8dfda36df61e8d2aca81f2525e564ceeca629181d95ddd72d` |
| `build/nr17-agent-history/product-regression.log` | `c7a5a420da87bc4268e46b7fd548c33ebce6a41da7643e7a5c5f0c9110956165` |
| `build/nr17-history-integration/target/x86_64-pc-windows-gnu/debug/deps/jueony_editor_native-fb1a126315dbfe89.exe` | `f12d3a6e308dc9a7d41b7a4904e6630cdba31229856f237b7ec1d780a5e42c49` |
