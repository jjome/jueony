# NR-21 N029 병합 셀 변경 비교

기준 `8d01ef9b78aa3f4fe85bc84cd37963ef1923d45d`. 분할 비교 창의 양쪽에 같은 페이지·행·열을 표시하고, 변경 전 병합 상태와 변경 후 기존 격자·주 셀 유지 요약을 짧게 표시한다. 문구 교체 비교 창은 문단 번호와 UTF-8 범위, 선택된 원문과 교체 문자열만 표시한다.

이전에는 응답에 들어 있는 U+202E 같은 방향 제어 문자가 Win32 텍스트 상자에서 뒤 문자를 재배열할 수 있었다. 비교 텍스트에서 방향 제어·줄 구분 문자와 제어 문자를 눈에 보이는 이스케이프로 표현한다. 역슬래시 자체도 표시에서 구분한다. 보통 한글과 이모지는 그대로 보인다. 이 문자열은 표시용이다. 전송 승인, 별도 편집 승인, UTF-8 대상과 실제 교체 문자열은 기존 계약을 사용한다.

## 재현

준비 엔진 `51a97fdb577378f1`과 Windows GNU Rust 1.93.1의 오프라인 캐시를 사용한다. 검증은 임시 프로필과 합성 HWP·HWPX로 만든 비활성 Win32 데스크톱에서 실행한다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/n029-merged-target'
foreach ($filter in @('native_openai_replace_primary_release_menu', 'native_openai_split_primary_release_menu')) {
    cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
foreach ($filter in @('native_agent_replace_primary_roundtrip', 'native_agent_split_primary_approval_preserves_both_formats')) {
    cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

## 결과

캐시로 빌드한 `build/rhwp-wrap/n045-app/n029-merged-tests.exe`에서 네 필터가 모두 통과했다. HWP와 HWPX 실제 비교 대화상자의 읽기 전용 입력란에서 전체 문자열을 읽어, 문구 교체는 위치·범위와 방향 제어의 표시를, 분할은 두 패널의 위치와 구조 변경 요약을 확인했다. 합성 Unicode 제안은 편집 검토에서 취소했고, 보통 문자열 교체 및 기본 분할은 각각 승인 후 같은 형식으로 재열었으며 Undo 한 번으로 복원했다. 원본 파일은 보존됐다. 최대 길이 시각 배치, 실서비스 및 릴리스 빌드는 이 검수에서 실행하지 않았다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `n029-merged-replace.log` | `a75abc6ec2fe05a82284c01266576676e56625ee6302def55f04138f6064c535` |
| `n029-merged-split.log` | `0e2801fdf4a4464fe99babad4d295609cf3fcd691be5dd4e375eb3b9028bce6c` |
| `n029-merged-internal.log` | `c59673d11950de9a30e3d3a9ef590fe6ca647d25932eed2aa2f7549f5af9617b` |
| `n029-merged-split-internal.log` | `97a1bf5fc57417b886d17d180d7d74b660038fb2efb64e419f3d50dda42e5a0d` |
