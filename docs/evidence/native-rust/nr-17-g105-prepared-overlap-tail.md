# NR-17 G105 준비된 겹침 표 HWP의 본문·캡션 원점

기준 `fc9a53c961cb44a4e708198859fe7202978411d4`. 기존 합성 검수 묶음의 `evidence/file-preservation-2026-10-17/overlap-body-native`에서 아래 HWP를 복사했다. 입력 SHA-256을 과거 검수 매니페스트와 대조했고 테스트 자체에서도 확인한다.

| 입력 | SHA-256 | 두 차례 HWP 저장·재열기 |
| --- | --- | --- |
| `multiline.hwp` | `7efc35816157338223ac3a7e2a0df61a572e56a55affbf47f3010f845e6ab524` | 1쪽, 표 문단 1·2, 후속 본문 문단 3에 15줄, 원시 첫 vpos 12677 HWPUNIT, 첫 렌더 줄 원점 (113.39, 271.96) DIP |
| `caption-multiline.hwp` | `8fa62ef0ff3711ff814773d8d361dffd947d34fa62cbc3b2cdfd12afc304ee61` | 1쪽, 같은 두 표, 후속 본문 문단 3에 7줄, 원시 첫 vpos 14527 HWPUNIT, 첫 렌더 줄 원점 (113.39, 296.63) DIP. 캡션 원점 (117.16, 279.52) DIP, 소유자 구역 0·문단 2·표 컨트롤 0 |

인덱스·vpos·UTF-16 시작과 Unicode 연속 원문을 직접 본문 줄별로 대조했다. 원시 vpos는 두 사례 모두 1600 HWPUNIT씩 증가한다. 두 표 프레임 전체가 유지됐고 캡션은 직접 본문과 별도 소유자로 비교했다. 네 사본의 전체 바이너리가 각각 입력과 동일했고 입력 경로도 변경되지 않았다.

## 범위와 재현

준비 엔진 `51a97fdb577378f1`의 베이스 `1a76570e833917d15817415a53c09ad61ab3203f`와 패치 254개를 매니페스트로 대조했다. Windows GNU Rust 1.93.1에서 기존 동일 엔진 캐시로 현재 래퍼와 표적 시험을 빌드했다. 기존 엔진의 Native HWP5 스냅샷 보정은 편집 세션 및 직접 본문 줄의 정확한 일치를 요구한다. 이 회차는 이미 준비된 지원 사례의 보존을 검증한다. 오래된 캐시의 최초 보정, 복합·불명확 원점의 수정, HWPX 교차 저장, Win32 저장 대화상자는 미검증이다. 제품 로직은 수정하지 않았다.

```powershell
$env:G105_SYNTHETIC_CORPUS = 'C:/Users/jjome/Documents/work/projects/jueony/jueony/build/jueony-review-cross-format-table-layout-20261122-r4/evidence/file-preservation-2026-10-17/overlap-body-native'
$env:G105_OUTPUT = (New-Item -ItemType Directory -Force build/rhwp-wrap/nr17-g105-fc).FullName
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/nr17-g105-fc/cargo-target --test overlap_tail_storage -- --ignored --test-threads=1 --nocapture
```

표적 1건 통과. 실제 캐시 하니스는 `build/rhwp-wrap/nr17-g105-fc/overlap-tail.exe`이며 최종 로그 `g105-final.log` SHA-256은 `5a7325abcae549b15015a56d000dea9015fd9c6bd8c08d13e317f95f90e60276`이다.
