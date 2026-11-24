# NR-14 A022 Win32 단순 머리말·꼬리말 삭제

기준 `5f6299c328b4a347d81962e79bc8bc2669e50e1b`. 검증 소스 `4443cd2efd8080dc03010ba7f1d37a382833784e`. 로컬 ref `codex/nr14-a022-5f6299c3`.

**현재 구역 머리말 삭제**와 **현재 구역 꼬리말 삭제**는 표시된 쪽의 구역과 렌더링 원본 정의의 구역을 대조한다. 두 구역이 일치하면 확인창을 열어 적용 쪽과 구역 번호, 이어받는 쪽에 미치는 영향을 표시한다. 상속 표시에서 실행한 명령은 확인창을 열기 전에 중단된다. 원래 정의는 선언 구역의 쪽을 표시한 뒤 삭제할 수 있다.

기존 단일 문단 조회, 원본 재구성 검사, 네이티브 삭제와 Undo 이력을 사용했다. 네이티브 삭제가 남기는 CTRL_DATA 슬롯은 주소에 맞춰 제거하며, 대상 구역의 예상 변경과 이웃 구역·리소스를 확인한다. 모달 승인 후에는 같은 탭 소유자, 버전, 쪽, 캐럿 및 주소를 다시 대조한다.

## Win32 결과

격리 실제 창에서 HWP·HWPX 각각의 머리말·꼬리말에 대해 상속 쪽에서 확인창 없이 거절하고, 선언 쪽에서 취소와 명시 승인을 검사했다. 원본 파일은 저장 전까지 같았고, 삭제 후와 한 단계 Undo 후에 저장·재열기해 두 쪽의 표시, 직접 선언 목록, 이웃 종류 및 둘째 구역 본문을 대조했다. 취소·승인 후 표시 쪽 및 본문 캐럿과, Undo를 포함한 편집기 포커스를 확인했다. 기존 상속 편집과 메뉴 ID 검사도 통과했다.

초기 창 검사가 드러낸 렌더 트리의 기본 구역 값은 소유 판정에서 제외하고 페이지네이션의 구역 번호를 사용했다.

Win32 표적 3개와 엔진 표적 9개가 통과했다. 엔진 검사에서는 홀짝 구분, 잘못된 컨트롤 주소와 복합 문단의 거절, 양형식 재열기 후 다른 구역의 별도 직접 정의 및 체크포인트 전체 바이트를 확인했다. 최종 로그는 `build/rhwp-wrap/a022/*-verified.log`에 있다.

## Agent

웹 와이어 스키마에 `delete_header_footer(section, story, pageKind, originalText)`가 선언돼 있다. 네이티브 Agent의 공급자 등록과 승인 적용은 `replace_body_text`를 처리하며 A022의 삭제 도구, 승인 및 실행 연결은 비어 있다. 모델 호출은 실행하지 않았다. [웹 와이어 스키마](../../../apps/editor/src/modules/document/public/wire-schema.mjs) · [네이티브 계약](../../../apps/editor-native/src/model_runtime/mod.rs) · [네이티브 승인 적용](../../../apps/editor-native/src/agent_review.rs)

## 재현

Windows GNU Rust 1.93.1 및 격리 worktree의 준비 엔진 `51a97fdb577378f1`을 사용했다. 기준 사이의 엔진 패치 집합은 같다.

```powershell
$out = 'build/rhwp-wrap/a022'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::header_footer::tests -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/engine-header-footer-verified.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$filters = @(
    'direct_story_delete_preserves_inherited_scope_and_neighbors_in_both_formats'
    'inherited_story_edits_restore_win32_body_focus_in_both_formats'
    'win32_menu_ids_match_only_genuine_menu_commands'
)
foreach ($filter in $filters) {
    cargo test @common --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter-verified.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

지원 범위는 구역 첫 본문 문단에 있는 단순한 직접 선언이다. 상속 표시만 해제하는 기능, 복합 머리말·꼬리말, 독립 한글 앱, 물리 키보드·IME 및 네이티브 Agent 실행은 `NOT_RUN`이다.
