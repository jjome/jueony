# NR-21 A018 OpenAI 점 책갈피 제품 흐름 프로토타입

기준은 `639c8fa4fdbb691f2f6c654faf7f3e419c61d0c1)이다. `00b10655`의 합성 OpenAI Responses wire와 기존 [내부 책갈피 승인](nr-21-a018-point-bookmark-agent-approval.md)을 재사용했다.

격리 Win32 시험 빌드에서 AI 메뉴의 **OpenAI 점 책갈피 제안 (시험)**을 선택하면 일반 본문의 현재 캐럿을 캡처한다. 실제 Win32 요청·전송 검토와 기존 기관 정책 검사를 거친 뒤 기존 `ModelSession` worker를 시작한다. 문서 본문·경로·좌표는 요청에 넣지 않는다. 캡처한 편집기와 대상은 로컬 worker 결과에만 남는다.

OpenAI 응답의 단일 슬롯 0과 이름만 기존 편집 검토에 넘긴다. 검토 창은 이름과 구역·문단·UTF-8 위치를 표시한다. 명시 승인 뒤 기존 원본 확인과 같은 형식 사본 재열기에서 책갈피·본문 검증을 통과해야 적용한다. 경로·오프셋·문서 지정, 추가 필드·복수 도구·미완료 응답은 적용 큐에 들어가지 않는다.

이 후보의 메뉴 및 worker는 `test`, `native-isolated-desktop-tests`, `model-loopback-tests`가 함께 켜진 앱 테스트 빌드에만 있다. 합성 모델 이름과 키를 고정하고, 시험이 주입한 localhost 포트가 없으면 중단한다. 계정 키 저장과 세션 제공자 설정은 사용하지 않는다. 기존 제공자와 본문 재작성 스키마, 기관 정책 구현에는 변경이 없다. 실서비스에서는 실제 응답 봉투 호환성, 배포 메뉴와 관리·계정 경계를 별도로 검증해야 한다.

## 재현

준비 엔진 `51a97fdb577378f1`의 매니페스트 패치 254개 이름·해시를 worktree와 대조했다. Windows GNU Rust 1.93.1과 캐시로 빌드한 `build/rhwp-wrap/n045-app/a018-menu-tests.exe`에서 필터를 실행했다. 외부 호스트에 연결하지 않았다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a018-menu-target'
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
foreach ($filter in @('native_openai_bookmark_menu_prototype', 'native_institution_policy_guards_model_menu_dispatch', 'native_agent_point_bookmark_approval', 'native_openai_rewrite_wire_integration')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' win32_menu_ids_match_only_genuine_menu_commands -- --nocapture
```

## 결과

HWP·HWPX에서 각각 17개 사례가 통과했다. 전송·기관 정책 거절에서는 worker가 시작되지 않았고 리스너 연결이 없었다. 범위 선택과 루프백 포트 미주입도 worker 시작 전에 거절했다. 정상 wire에서는 메뉴 명령이 기존 worker를 시작했고 실제 응답은 동일한 편집 승인 창을 열었다. 검토 전 또는 승인 후 캐럿 변경은 제안을 무효화했다. 정상 승인에서 저장 전 디스크 원본, 저장 후 책갈피·본문 재열기, 한 단계 Undo 및 Undo 후 저장 재열기를 확인했다. 시작 시 선택한 다른 세션 공급자와 메모리 내 자격증명 상태도 보존됐다.

`build/rhwp-wrap/n045-app` 아래의 실행 로그는 다음과 같다.

| 로그 | 결과 | SHA-256 |
| --- | --- | --- |
| `a018-menu-app.log` | Win32 메뉴 및 OpenAI 합성 34개 사례 통과 | `62a5f571c8441aceb1ee145268f3fa9ff344f92b928b311300cdf5790d745392` |
| `a018-menu-policy.log` | 기관 정책 회귀 통과 | `5745ef199df0bd504d2de2033c1ced35df8170a8f461c3e8e45ea945edc7181b` |
| `a018-menu-internal.log` | 내부 승인 회귀 통과 | `7e0006c55341210dd37023ba034d5c71286d2b4cc58e7125a9e49fb0304eee17` |
| `a018-menu-rewrite.log` | 기존 OpenAI 본문 재작성 회귀 통과 | `ff84a9966465f1e85ba4e3226f349c46cb174adde40293c71dd7fc1c514f69c6` |
| `a018-menu-ids.log` | 실제 Win32 메뉴 ID 등록 회귀 통과 | `ab94a40010e4d9a22f19b0033243e6c00d67c8b086f6364b569fb1ab2950a3f9` |
| `a018-menu-ordinary.log` | 테스트 플래그 없는 앱 진입점의 `rustc --emit metadata` 통과 | `0d7c9564a978c6070b20d49e0868834389f55e86495e436d622210af45485cf2` |
