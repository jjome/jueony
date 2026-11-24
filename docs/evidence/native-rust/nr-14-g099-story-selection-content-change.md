# NR-14 G099 문서 내용 변경 후 저장 선택 회귀

기준은 `f12901eff11b3020b42cfd717107a8b414c488eb`이며 작업 ref는 `codex/nr14-g099-story-change-f12901ef`다.
검증 소스는 `fd694f49da3b29fc6c0db0338f11abfe9e32c016`이다. 관찰한 범위에서는 기존 지문 검사가 변경된 문서에 대한 복원을 차단했다.

- 각주와 미주가 서로 다른 본문 문단에 있는 합성 HWP·HWPX를 사용했다. 같은 업무에서 원래 파일의 각주 캐럿, HWP 미주의 역방향 선택, HWPX 미주의 접힌 캐럿을 새 Win32 프로세스에서 확인한다. 다른 업무와 바이트가 같은 다른 경로도 검사한다.
- 같은 경로의 합성 복사본에서 인접 본문 문단에 `새🧪`를 쓰고 별도 문단에 2×2 표를 삽입한다. 두 형식에서 해당 문단과 표를 재열어 확인하고 각주·미주를 소유한 두 문단의 내용을 비교한다. 교체 전 탭과 교체 후 새 프로세스에서 이전 보기 선택이 적용되지 않는지 확인한다.
- 기존 머리말 Win32 재시작 검사에서는 원래 머리말의 선언과 Unicode 텍스트를 유지한 채 같은 문서의 본문을 변경한다. 열린 문서와 재열기에서 저장 범위를 거절하는지 확인하고 문서 바이트를 비교한다. 꼬리말 자체를 변경하는 기존 회귀도 포함한다.

Win32 회귀 3건과 머리말·꼬리말의 소유자, 업무 경계, 홀짝 상속 및 본문 캐럿 복귀 통합 검사 2건이 통과했다. 아래 명령이 로그 4개를 기록한다.

## 재현

Windows GNU Rust 1.93.1과 로컬 준비 엔진 `51a97fdb577378f1`을 사용한다. 준비 매니페스트의 패치 SHA-256 254개를 확인했다. 테스트는 임시 업무 프로필 및 합성 자료에서 Win32 모달을 구동한다.

```powershell
$out = 'build/rhwp-wrap/g099-story-change'
New-Item -ItemType Directory -Force $out | Out-Null
$env:APPDATA = Join-Path (Resolve-Path $out) 'profile/roaming'
$env:LOCALAPPDATA = Join-Path (Resolve-Path $out) 'profile/local'
New-Item -ItemType Directory -Force $env:APPDATA,$env:LOCALAPPDATA | Out-Null
$common = '--offline','--locked','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/g100/target'
foreach ($filter in @('endnote_view_win32_preserves','story_selection_restarts_with_original_owner','footnote_view_win32_preserves')) {
    cargo test @common --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/$filter.log"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
cargo test @common --test native_header_footer story_selection -- --nocapture --test-threads=1 2>&1 | Tee-Object "$out/native_header_footer.log"
exit $LASTEXITCODE
```

외부 한글 앱, 탐색기 파일 연결 및 물리 키보드·IME는 미실행이다.
