# NR-17 / NR-21 승인 편집 이력과 pack 통합

로컬 main `e56670185674eb63c30d33cdab12cc580a764dc8`에서 기존 승인 본문 이력 `c57e52450f0e8343bafafd13762765c78fc54b49`를 `f05b0890`으로 적용했다. Pack 객체 규칙은 독립 커밋 `df577698d922c41fb9762eb19b94c04ad1f5c009`에 있다.

작업 중 합류한 기존 pack 예약 작업자의 기준 `09dd7a6764d66b90e83d4275303625bdf7141dd8`도 병합했다. 검증 소스는 `40ad039b1f738415ce319b1c5afe3491c6d99795`다. `WorkspaceHistory`의 전후 조회와 기존 pack 예약 메서드를 함께 보존하고 예약 구현은 그대로 받아들였다.

- 일반 버전의 `document`와 `metadata-v1`, 승인 AI 버전의 추가 `before`를 허용한다. 항목 이름과 Blob 모드·객체 종류를 검사하고, 중복 제거와 기존 개수·크기 제한을 전후 바이트 모두에 적용한다. Pack 작업의 예약·실행 책임은 기존대로 둔다.
- 합성 HWP와 HWPX 각각에서 일반 버전과 승인 버전을 같은 문서에 게시했다. 적용 전 바이트는 승인 버전에만 저장했다. 새 bare 저장소에 pack과 ref만 복사하고 두 버전을 다시 열었다. 일반 버전의 적용 전 조회는 `None`이며, 승인 버전은 적용 전후가 원본 합성 바이트와 일치했다.
- 이력 프로필 위치 조회 실패는 편집을 중단시키지 않는다. 바인딩된 업무 원본의 권한·잠금·신원 확인과 승인 개정 및 렌더 검사에는 기존 거절 계약을 적용한다. 문서 ID와 Git 저장소는 편집이 성공한 뒤에 접근하며, 이후 기록 실패는 편집 성공과 함께 별도 상태로 반환한다. Win32 이력 경로 조회는 미리보기의 가변 대여 중에 같은 미리보기를 다시 빌리지 않는다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml -p jueony-document-history-gix --test native_versions
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native preview::tests::approved_agent_body_review_publishes_one_workspace_event -- --exact --test-threads=1
```

`build/nr17-agent-pack/pack.log`는 6건 통과, 기본 제외 2건을 기록했다. SHA-256은 `c15df2bbc1a84d9c283a48cae083cfe0d3aa05a6f4d8cdacf289ad8bff352334`다.

제품 승인 하니스 1건에서 HWP/HWPX 취소, 정상 승인과 단일 사건, 이력 프로필 조회 실패, Git 경로 차단, 이력 조회 실패가 겹친 승인 후 업무 잠금, 원본 바이트 보존을 확인했다. 같은 제품 테스트 EXE를 빈 PATH에서 실행했을 때 `agent_review::tests::` 23건과 G067·G068 표적 2건도 모두 통과했다.

| 로컬 산출물 | SHA-256 |
| --- | --- |
| `build/nr17-agent-pack/approval.log` | `cfc75d78351399f146326048c824ab1bc8bd166aff91b61ee8af3eff3640c83e` |
| `build/nr17-agent-pack/body-regressions.log` | `438a744bb2915bf8b02c7468a9f76b57d8088d8e218278a96d0e5b3e4b6fb09b` |
| 병합본 `build/nr17-agent-pack/merged/pack.log` | `1b547fa58a69d9916504c4de75c4649b43feb8838f99b7c1b9c3f47eb8ed82f7` |
| 병합본 `build/nr17-agent-pack/merged/approval.log` | `a07ca23f8d24ae6e3724d1026aec63019fc4a0f8b4407b0810548591036d86e1` |
| 병합본 `build/nr17-agent-pack/merged/body-regressions.log` | `4c62c147a89bc973f759d3ea12a8ec4d462f373d6aa068a8d253fe004204ef5a` |
| 병합본 `build/nr17-history-integration/target/x86_64-pc-windows-gnu/debug/deps/jueony_editor_native-6399eb60e35ecd21.exe` | `7450a2775e4841dfcfabe5dde96c22f710f9521615c8f287e395e85fd0e673b0` |

병합본에서 pack 6건과 제품 승인 1건을 다시 통과했다. 병합본 EXE의 빈 PATH 회귀는 25건이 통과했다.

별도 구조 편집은 이 단계에서 이력 연결을 확장하지 않았다. 본문 문단 삽입·표·머리말과 꼬리말은 승인 타입과 적용 경로가 각각 있으며, 그 검토 범위에 맞춰 양형식 스냅샷과 실패 원복을 확인한 뒤 같은 사건 저장 API에 연결할 수 있다.
