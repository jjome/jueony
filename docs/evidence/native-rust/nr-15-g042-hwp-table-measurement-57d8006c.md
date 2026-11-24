# G042 HWP 직속 2×2 표의 행·열 균등 조판

기준은 `57d8006c00e8b16fb3ef9f41297d2090a333b1fd`다. 준비 엔진 `51a97fdb577378f1`의 격리 사본에 G042 패치 한 개를 적용했다. 래퍼는 기존 단일 페이지·단순 표·선택·원시 섹션 보존 검사를 유지하고 HWP에서는 2×2만 허용한다. 실제 변경이 발생한 트랜잭션 안에서 해당 직속 표의 측정 항목을 제거하고 기존 구역 재합성 및 페이지 계산을 호출한다. HWPX 균등 명령은 종전 측정 경로를 사용한다.

| 동일 합성 HWP 시료 | 원시 높이 (HWPUNIT) | 렌더 높이 (DIP) |
| --- | --- | --- |
| 입력 및 Undo | 3141, 6000 | 41.88, 80.00 |
| 수정 후 최초 적용·Redo·HWP 재열기 | 4571, 4570 | 60.95, 60.93 |

엔진 단독 진단에서 수정 전후 표의 공통 높이는 2564였다. 최초 적용, Redo, 재열기의 렌더 높이 벡터가 정확히 일치했다. 입력 HWP의 SHA-256은 진단 전후에 일치했다.

```powershell
cargo rustc --release --locked --offline --target x86_64-pc-windows-gnu --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr15-0913/release-target -p rhwp --lib -- -C opt-level=0
& 'build/rhwp-wrap/nr15-g042-measurement/run-probe.ps1'
& 'build/rhwp-wrap/nr15-g042-measurement/harness.exe' --include-ignored --test-threads=1 --nocapture native_g042_equalizes_verified_two_by_two native_hwpx_equal_rows native_hwpx_equal_columns native_table_cell_size_modal_guards
```

격리 산출물은 `build/rhwp-wrap/nr15-g042-measurement`에 있다. 엔진 단독 진단 로그 `patched-probe.log`의 SHA-256은 `2203b9a36b8f952b88ff382e988978b7febe728d771cbff404b4eef7eee34e8f`다. `probe.rs`, `run-probe.ps1`, `build-harness.ps1`에 수동 오프라인 검사 구성이 있다.

격리 Win32 하니스 4건이 통과했다. 양형식에서 단일 셀 선택의 균등 명령은 문서 버전·편집 상태·조판을 유지했다. 네 셀 선택에서 행·열 균등 명령은 각각 Undo/Redo를 기록했고, 행 균등만 적용한 중간 조판도 Redo와 일치했다. 같은 형식으로 저장한 사본을 다시 열어 셀 4개의 치수, `보존🙂` 본문, 페이지 내 셀 경계, 원본 바이트 재검사를 통과했다. 두 사본의 첫 페이지 PDF 생성 및 PDF 헤더 검사도 통과했다. HWPX 잔여치·높이 여유분과 양형식 수동 치수 창의 취소·오래된 대상 차단도 통과했다. `win32-final.log` SHA-256은 `eff61468358589c523d3d768f47451c5dd06ba9e046d3f6c037cfd32e1ac18b6`이다. PDF 실행 환경에는 D2Coding이 없어 글리프 픽셀 동등성은 확인 범위에서 제외했다.

패치를 포함한 입력 ID 계산값은 `14adbbf83c779371`이다. 기존 매니페스트를 재사용한 로컬 오버레이로 검사했다. 통합 전에 새 입력으로 정식 준비 매니페스트를 생성·검증하고 전체 Windows 래퍼 및 에디터 제품 검사를 실행해야 한다.
