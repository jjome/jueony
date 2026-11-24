# NR-15 B178 · 직속 Rectangle 크기 편집 조사

기준 `2ed35d81fa52a1a9eabf9a7c2a52a42aa5cf96b3`. 기존 Win32 P 키는 검증된 Rectangle의 배치 경계를 읽기 전용으로 표시한다. 래퍼의 `PageBasicRectangle`은 소유 주소·배치 경계·채움·선을 노출한다. 원본 꼭짓점을 유지하며 한 축만 변경하는 계약은 없다.

공식 255패치 준비 엔진 `14adbbf83c779371`에서 `set_shape_properties_native`는 `width` 또는 `height` 하나만 받아도 Rectangle의 로컬 꼭짓점 **두 축**을 `[0,w,w,0]`, `[0,0,h,h]`로 덮어쓴다. 직접 배치한 비회전 사각형의 원래 로컬 x는 `[100,8900,8900,100]`, y는 `[200,200,5800,5800]`이었다. 아래 네 경우 모두 메모리와 동일 형식 저장·재열기에서 좌표 변경을 재현했다.

| 형식 | 요청 | 저장 후 x | 저장 후 y |
| --- | --- | --- | --- |
| HWP, HWPX | 너비 10000 | [0,10000,10000,0] | [0,0,6000,6000] |
| HWP, HWPX | 높이 7000 | [0,9000,9000,0] | [0,0,7000,7000] |

네 경우 모두 옆 본문과 원본 파일 바이트가 일치했다. 재현의 좌표는 페이지 절대 위치가 아닌 도형 로컬 꼭짓점이다. 좌표 보존 조건이 깨져 제품 코드나 수동 승인 경로는 변경하지 않았다. 위치 픽셀·채움·선의 재열기 보존, Win32 편집과 단일 Undo는 미실행이다.

## 재현

같은 엔진의 Windows GNU 캐시에서 Windows GNU Rust 1.93.1로 실행한다. `$deps`에는 대상 캐시의 `x86_64-pc-windows-gnu/debug/deps`, `$hostDeps`에는 같은 캐시의 `debug/deps`를 지정한다. `$rust`는 rustc, `$link`는 LLVM MinGW gcc, `$runtime`은 Rust GNU의 `lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained` 경로다. 실행할 때 대상 캐시의 준비 매니페스트와 작업트리의 준비 매니페스트 SHA-256이 일치하고 sourceId·패치 개수가 각각 위 값과 255임을 확인했다.

```powershell
$out = 'build/b178-rectangle-size'
New-Item -ItemType Directory -Force $out | Out-Null
& $rust --edition=2021 --target x86_64-pc-windows-gnu "-Clinker=$link" `
    -C link-arg=-lucrt -C strip=debuginfo `
    -L "native=$runtime" -L "dependency=$deps" -L "dependency=$hostDeps" `
    --extern "rhwp=$deps/librhwp.rlib" `
    docs/evidence/native-rust/nr-15-b178-rectangle-size-probe.rs -o "$out/probe.exe"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
& "$out/probe.exe" "$out/samples" | Tee-Object "$out/test.log"
```

표적은 종료 코드 0으로 통과했다. 여섯 개의 합성 문서는 `build/b178-rectangle-size/samples`, 실행 로그는 `build/b178-rectangle-size/test.log`에 생성된다.
