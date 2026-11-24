# NR-14 A024 Win32 머리말·꼬리말 굵게

기준 `7c1d2ea0f74df2ef856c329bccf68a1fe190ee7f`. 검증 소스 `62fd3e4e71c7e767d50332ef23b75cd2fbbc91ee`. 로컬 ref `codex/nr14-a024-7c1d2ea0`.

**표시된 머리말 굵게**와 **표시된 꼬리말 굵게**는 비어 있지 않은 단일 본문 독립 선언의 한 줄·한 글자 모양 런 전체에 굵기를 적용한다. 직접 표시와 상속 표시 모두 실제 렌더링 원본 정의의 구역과 적용 쪽을 확인창에 표시한다. 기존 A023 정렬의 취소·승인 흐름을 재사용하고 A022 삭제의 직접 선언 한정은 유지했다.

승인 전에 캡처한 탭·버전·쪽·본문 캐럿·주소·원문을 다시 확인한다. 기존 문자 서식 포트와 예상 글자 모양을 대조하고, 적용 전후 원래 정의가 표시되는 각 쪽에서 한 줄인지 검증한다. 중첩·복합 소유, 복수 문단·혼합 런, 안전하게 재구성되지 않는 모양과 오래된 선택은 거절한다. 이미 굵게 표시되는 런은 편집 이력을 추가하지 않는다.

## 결과

격리 Win32에서 HWP·HWPX의 직접 머리말과 상속 꼬리말을 검사했다. 이전 쪽에서 캡처한 대상은 원래 소유 주소가 같아도 거절했다. 취소 때 원본 파일과 글리프 픽셀이 유지됐고, 승인 뒤 표시 창의 대상 영역 픽셀이 달라졌다. 한 번의 Undo로 픽셀과 본문 캐럿·편집기 포커스가 복원됐다. 저장·재열기에서 같은 컨트롤 주소와 문단 내용을 확인하고, 선언 쪽과 상속 쪽에서 각각 굵은 렌더링 런을 대조했다.

엔진 12개 검사에서 두 형식의 혼합 런, 줄바꿈 된 단일 런, 복수 문단 및 잘못된 주소 거절과 원본 바이트 보존을 확인했다. 적용 후 다시 연 파일의 SVG 렌더와 글자 모양을 확인했다. 고정 엔진의 Skia PNG 기능을 끈 빌드에서는 Win32 창 픽셀을 직접 읽었다.

Win32 5개 검사에서 A023 가운데 정렬, A022 직접 선언 삭제와 상속 표시 삭제 거절, 기존 상속 편집, 메뉴 ID 회귀도 통과했다. 최종 로그는 `build/rhwp-wrap/a024/engine-story-final.log` 및 `*-verified.log`다.

## Agent

웹 와이어 스키마에는 `format_header_footer`가 선언돼 있다. 네이티브 Agent 공급자와 승인 적용 경로는 `replace_body_text`를 처리하며, A024를 직접 실행하는 공급자 도구·미리보기·승인 연결은 비어 있다. [웹 와이어 스키마](../../../apps/editor/src/modules/document/public/wire-schema.mjs) · [네이티브 계약](../../../apps/editor-native/src/model_runtime/mod.rs)

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 격리 worktree와 시험 프로필을 사용했다.

```powershell
$out = 'build/rhwp-wrap/a024'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
cargo test @common --manifest-path engine/rhwp-wrap/Cargo.toml --lib rhwp::header_footer::tests -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/engine-story-final.log"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
foreach ($filter in 'window_inherited_story_test','win32_menu_ids_match_only_genuine_menu_commands') {
    cargo test @common --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter-verified.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

크기와 기타 글자 속성, 독립 한글 앱, 물리 키보드·IME, 네이티브 Agent 실행은 `NOT_RUN`이다.
