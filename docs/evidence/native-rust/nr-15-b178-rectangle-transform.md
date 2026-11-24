# NR-15 B178 · 직속 Rectangle의 한 축 크기 변경 계약 조사

기준 `618855bc452616c4fe9d2a16326cc863344f6d2e`. 기존 범용 setter가 두 축 꼭짓점을 다시 쓰는 시료를 재사용했다. 이번 Windows 표적은 원본 IR을 복제하고 대상 축의 공통 크기와 현재 크기만 바꿨다. 대상 구역의 raw 스트림을 비운 후 `set_document`로 조판을 다시 구축했다.

| 동일 형식 저장·재열기 | 변경 전 배치 x/y/w/h | 너비 10000 이후 | 높이 7000 이후 |
| --- | --- | --- | --- |
| HWP | 160 / 240 / 120 / 80 | 160 / 240 / 133.3 / 80 | 160 / 240 / 120 / 93.3 |
| HWPX | 160 / 240 / 120 / 80 | 160 / 240 / 133.3 / 80 | 160 / 240 / 120 / 93.3 |

각 원래 문서를 다시 열어 한 축씩 별도로 검사했다. 네 경우 모두 예상 Rectangle IR 전체와 재열기 IR이 일치했다. 비교에는 양축 꼭짓점, 변환 행렬·회전 중심, 원래 크기, 반대축, 채움과 선, 객체 배치 속성이 포함된다. 렌더러의 쪽 제어 투영에서 변경 축 외 위치·크기·소유 주소·배치 값이 그대로였으며, 재열기 전후 투영도 일치했다. 인접 본문 문자열과 디스크 원본의 바이트는 보존됐다.

## 공개 포트 검토

합성 시료는 일반 사각형 하나가 있는 한 구역이며 회전과 그룹이 없다. `set_document`는 문서 전체의 파생 상태와 canvas metrics를 다시 구성하고 내장 자원 epoch를 갱신한다. 이 표적은 그 경로가 혼합 문서의 조판 상태와 편집 이력을 유지하는지 검증하지 않았다. 기존 P 키 창과 공개 래퍼는 그대로 유지했다.

후속 공개 계약은 지정한 직속 소유자 하나를 확인하고 회전·대칭·그룹·복수 후보 및 중첩 주소를 변경 전에 거절해야 한다. 상대 크기 제한, 비정규 변환과 HWPX의 0 크기 sentinel도 표적을 추가하기 전까지 지원 범위에서 제외한다. 생산 경로 후보는 주소가 지정된 구역의 무효화와 한 번의 Undo를 검증해야 한다. 이번 검증으로는 새 upstream 패치 필요 여부를 확정하지 않았다. 지원 외 거절·Undo·Win32와 인접 본문의 픽셀 조판 검증은 미실행이다.

## 재현

동일한 준비 매니페스트의 SHA-256, 엔진 `14adbbf83c779371`, 패치 255개를 확인한 Windows GNU 캐시와 Rust 1.93.1을 사용했다. `$deps`는 캐시의 `x86_64-pc-windows-gnu/release/deps`, `$hostDeps`는 같은 캐시의 `release/deps`다. `$rust`, `$link`, `$runtime`의 의미는 [기존 Rectangle 재현](nr-15-b178-rectangle-size.md)과 같다.

```powershell
$out = 'build/b178-rectangle-transform'
New-Item -ItemType Directory -Force $out | Out-Null
& $rust --edition=2021 --target x86_64-pc-windows-gnu "-Clinker=$link" `
    -C link-arg=-lucrt -C strip=debuginfo `
    -L "native=$runtime" -L "dependency=$deps" -L "dependency=$hostDeps" `
    --extern "rhwp=$deps/librhwp.rlib" `
    --extern "serde_json=$deps/libserde_json-0a46590407aff393.rlib" `
    docs/evidence/native-rust/nr-15-b178-rectangle-transform-probe.rs -o "$out/probe.exe"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
& "$out/probe.exe" "$out/samples" | Tee-Object "$out/test.log"
```

종료 코드 0. 로그와 합성 원본·산출물은 `build/b178-rectangle-transform`에 있다.
