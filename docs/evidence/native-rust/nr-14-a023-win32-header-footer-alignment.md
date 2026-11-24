# NR-14 A023 Win32 머리말·꼬리말 가운데 정렬

기준 `0ea4457290a90c97f492ae1c6594e3fefe8bf67f`. 검증 소스 `d876b7656fdb23ad7d651127a925b999b31e53b0`. 로컬 ref `codex/nr14-a023-0ea44572`.

현재 쪽에서 표시되는 단일 단순 머리말 또는 꼬리말에 가운데 정렬을 적용한다. 직접 선언과 상속 표시 모두 렌더링 원본에 해당하는 저장 구역·본문 문단·컨트롤·홀짝 주소를 찾는다. 확인창에는 원래 정의의 구역과 적용 쪽, 상속에 미치는 영향을 표시한다. 기존 A022 삭제 메뉴는 직접 소유 쪽 제한을 유지한다.

확인 뒤 탭 소유자, 문서 버전, 표시 쪽, 본문 캐럿과 정확한 정의 주소를 다시 확인한다. 예상한 문단 모양 한 건의 재사용 또는 추가 외에는 텍스트, 글자 모양, 소유 구역의 다른 내용과 이웃 구역을 변경하지 않는다. 복합 문단, 모호한 정의와 원본이 안전하게 재구성되지 않는 경우를 거절한다. 이미 가운데 정렬된 문단은 Undo를 생성하지 않는다.

## 결과

엔진 표적 10개 통과. HWP·HWPX에서 홀짝 적용 주소, 잘못된 주소 및 복합 문단의 거절, 재실행 시 바이트 보존, 정의와 인접 구역의 텍스트·글자 모양·문단 모양, 원래 체크포인트 바이트를 확인했다.

격리 Win32의 직접 머리말과 상속 꼬리말에서 취소·승인·동일 명령 재실행과 현재 쪽의 가로 렌더링 위치를 확인했다. HWP·HWPX에서 원본 파일이 저장 전까지 보존됐고, 저장·재열기 시 직접 선언과 상속 쪽의 정확한 원래 주소, 목록과 정렬 위치를 대조했다. 한 단계 Undo 후 저장·재열기에서 기존 가로 위치를 복원했고 모달과 Undo 뒤 본문 캐럿·포커스를 확인했다.

Win32 검사 4개 통과. 기존 상속 편집, 직접 삭제와 상속 쪽 삭제 거절, 메뉴 ID를 함께 검사했다. 최종 로그는 `build/rhwp-wrap/a023/engine-story.log`와 `*-verified.log`다.

## Agent

웹 와이어 스키마에 `format_header_footer_paragraph`가 선언돼 있다. 네이티브 Agent의 공급자 도구와 사용자 승인 경로는 `replace_body_text`를 처리하며 A023 문단 정렬은 네이티브 Agent에 직접 연결돼 있지 않다. 외부 모델은 호출하지 않았다. [웹 와이어 스키마](../../../apps/editor/src/modules/document/public/wire-schema.mjs) · [네이티브 공급자 계약](../../../apps/editor-native/src/model_runtime/mod.rs) · [승인 적용](../../../apps/editor-native/src/agent_review.rs)

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 격리 worktree를 사용했다.

```powershell
$out = 'build/rhwp-wrap/a023'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::header_footer::tests -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/engine-story.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
foreach ($filter in 'window_inherited_story_test','win32_menu_ids_match_only_genuine_menu_commands') {
    cargo test @common --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter-verified.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

다른 문단 속성·정렬값, 독립 한글 앱, 물리 키보드·IME, 네이티브 Agent 실행은 `NOT_RUN`이다.
