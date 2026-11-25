# NR-17 / NR-21 승인 구조 편집의 업무 이력

제품 기준은 `baea9661988ef9e54571cf323a6937d65ffde2fe`다. 본문에 연결했던 업무 이력 캡처와 기록을 `ModelSession::apply_document_review`의 공통 승인 경계로 옮겼다. 대기열 승인과 현재 문서에 대한 적용 성공이 필요하며, 개정이 실제로 바뀌었을 때만 전후 스냅샷을 게시한다. 파일 권한·신원과 각 편집의 기존 범위 검사를 적용한다. 정상 편집 후 Git 쓰기 실패는 별도 성공 상태와 안내로 전달하고, 문서 원본은 일반 저장 때까지 그대로 유지한다.

Git 사건 하나에서 적용 전후 바이트를 원자적으로 게시한 뒤 기존 비동기 pack 작업에 해당 ref를 요청한다. Pack 예약과 실행의 제한, deduplication, 실패 정책은 기존 작업자를 사용한다.

Windows GNU 오프라인 재현은 기존 고정 엔진과 캐시에서 실행했다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml -p jueony-document-history-gix --test native_versions
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --no-run
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --lib automatic_history::tests -- --test-threads=1
```

- Git 라이브러리 표적 7건 통과, 기본 제외 2건. 새 테스트는 각 형식에서 승인 사건을 기록한 뒤 별도 pack 명령 없이 생성된 pack과 ref만 새 저장소로 복사해 적용 전후가 정확히 같은 바이트인지 확인한다.
- Pack 연결 커밋은 `8222488375e2fe4bf07311989a9e940d85c58688`이다. 원시 로그 `build/nr17-structure-history/pack.log`의 SHA-256은 `2981415a1c85d9cdabe6ac54362d1a366c7d2d76a93daba78a7ae3107d7d3a00`이다.
- 제품 Windows 테스트 EXE를 빈 PATH와 격리 TMP에서 아래 정확 이름마다 `--exact --test-threads=1 --nocapture`로 실행했다. 5건 모두 통과했다. 본문 이력 2건도 제품 라이브러리에서 통과했다.

| 제품 표적 | 관찰 |
| --- | --- |
| `preview::tests::approved_agent_body_review_publishes_one_workspace_event` | HWP/HWPX에서 취소·정상 승인·이력 경로 및 Git writer 실패 분리·승인 후 업무 잠금·원본 보존 |
| `preview::table_pagination::tests::a007_page_break_only_approval_keeps_cell_page_and_title_flags` | 양형식 Row→None, None→Cell, Cell→Row. 사건의 양쪽 스냅샷에서 쪽 나눔과 인접 셀을 재열고, 셀 위치와 제목 속성, 원본 바이트, Undo 한 번 확인 |
| `preview::agent_header_footer::tests::a021_local_story_creation_requires_current_confirmed_review` | 양형식 머리말과 꼬리말 생성. 취소·다른 탭·다른 쪽·승인 후 업무 잠금에서 이력 및 Undo 미생성, 성공 사건 양쪽 재열기, 원본과 Undo 확인 |
| `preview::tests::g067_agent_render_failure_keeps_dirty_view_and_both_history_stacks` | 렌더 실패 시 원복과 Undo/Redo 회귀 |
| `preview::tests::g068_recovery_render_cannot_authorize_a_new_document_or_revision` | 복구 렌더의 이전 승인 재사용 거절 |

| 로컬 산출물 | SHA-256 |
| --- | --- |
| `build/nr17-structure-history/product-build.log` | `12bc51deed8dca4e3196d8560bfed81471cd09dc0b9b6c6186bf1bf9de3f513d` |
| `build/nr17-structure-history/product-tests.log` | `ab6dfe3826c50b046f904b98e3b68cdbf8da0a54a4fa1a04de2dbf8982784e53` |
| `build/nr17-structure-history/library-tests.log` | `cbbfa2d49e4a5eb75bf511d804211837417eb0a61d6122f3daa90b8d19c4b810` |
| `build/nr17-history-integration/target/x86_64-pc-windows-gnu/debug/deps/jueony_editor_native-6399eb60e35ecd21.exe` | `d0953edeab4aff93a64b2a6655a0c3b14217bc5e83599bd1ad81f9495e316a1b` |

검증 대상은 공통 승인 컨트롤러다. 별도 적용 컨트롤러와 설치판 HWND 입력은 이 경계의 제품 하니스 검증에 포함하지 않았다.
