# NR-21 A019 점 책갈피 이름 변경 내부 승인

기준은 `4da304fdde12b57c26363e1d490f3ef8b18be66f`이다. `Preview::capture_agent_bookmark_rename`은 수동 이름 변경과 같은 본문 캐럿 조회로 기존 이름, 포인트와 컨트롤 주소를 캡처한다. A018의 편집기 소유자, 문서 리비전, UTF-8 위치와 문단 지문 검사도 적용한다.

내부 Win32 진입점 `WindowState::review_agent_bookmark_rename`은 캡처와 슬롯 0의 새 이름 하나를 받는다. 좌표, 주소, 이전 이름은 호출자가 지정하지 않는다. 기존 이름과 새 이름 및 위치를 비교 모달에서 표시하며, 명시 승인 뒤 기존 적용 큐가 한 번만 처리한다. 취소, 동일 이름과 동명, 잘못된 슬롯, 이동한 캐럿이나 탭, 수동 이름 변경으로 오래된 캡처를 거절한다.

적용은 기존 원본 변경 확인과 같은 형식의 사본 저장·재열기 검사를 재사용한다. 사본에서 캡처한 책갈피만 이름이 바뀌었는지 전체 목록을 대조한다. 통과한 경우에만 수동 포트가 사용하는 엔진 이름 변경으로 본문에 한 번 적용한다. 실제 공급자 도구, 배포 메뉴, 정책과 자격증명에는 변경이 없다.

## 재현

준비 엔진 `51a97fdb577378f1` 매니페스트의 254개 패치와 SHA-256을 기준 worktree에서 검증했다. 실제 실행은 Windows GNU Rust 1.93.1의 캐시 기반 `rustc --test` 빌드 `build/rhwp-wrap/n045-app/a019-tests.exe`를 사용했다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a019-target'
foreach ($filter in @('native_agent_point_bookmark_rename_approval', 'native_agent_point_bookmark_approval', 'native_openai_bookmark_release_menu', 'native_institution_policy_guards_model_menu_dispatch', 'native_openai_rewrite_wire_integration')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' win32_menu_ids_match_only_genuine_menu_commands
```

실제 사용자·운영 키·외부 호스트는 사용하지 않는다. 실제 모델 연동과 메뉴 노출, 복합 구조, 전체 릴리스 빌드는 미검증이다.

## 결과

HWP·HWPX 각각 9개 사례가 통과했다. 승인 전과 거절 시 디스크 원본을 유지했다. 성공 후 별도 엔진으로 재열어 책갈피 주소와 포인트, 인접 책갈피와 본문 보존을 확인했다. 한 번 Undo한 뒤 저장·재열기에서도 기존 이름이 복원됐고 추가 Undo 항목은 없었다. 기존 A018 제품 메뉴 및 내부 승인, N045, 본문 재작성, 메뉴 ID 회귀도 통과했다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `a019-app.log` | `e1fc76050a5ff2734d2a278c73cf66eb1791bf5b788d3be6bc66cb8c5bbdba29` |
| `a019-a018-menu.log` | `7839073a2eafb808616f1720b6e1ddaf369e444a8741089c9ef24d3bfdb0a953` |
| `a019-internal.log` | `cab396b07281129a9112886730c0aaef0d8911a6f695d30577737aed364f7f0a` |
| `a019-policy.log` | `97db5fdb238f1e1a54f3c129363d733ad1ff5e963bc65056c9b47bcf6edab73f` |
| `a019-rewrite.log` | `aa4d3b0b5244f7c1e9620fca5b4c5f1f1cc91085e460d3c9f594984d96fb62c9` |
| `a019-ids.log` | `3964840ace5a7cee281add497440ce5a4f746f0a8c6c6e41725b52a4ff946369` |
