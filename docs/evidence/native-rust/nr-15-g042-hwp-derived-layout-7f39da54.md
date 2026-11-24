# G042 HWP 최초 균등 적용과 Redo 조판 차이

기준 `7f39da54cd6d837d7ea7c786a421ba7a8aa0bf0a`. 준비 엔진 `51a97fdb577378f1`과 Windows GNU Rust 1.93.1로 독립 엔진 진단기를 빌드했다. 직속 2×2 표에 열 너비 6000·8000, 행 높이 3141·6000 HWPUNIT와 마지막 셀의 합성 본문 `보존🙂`를 넣고 HWP로 저장해 입력으로 사용했다. 이 진단기의 HWP 저장 높이 필드 `common.height`는 재열기 이후 전 구간에서 2564였으며, 비교한 행 높이는 셀의 원시 높이다.

| 상태 | 원시 행 높이 (HWPUNIT) | 렌더 셀 높이 (DIP) |
| --- | --- | --- |
| 입력 재열기 | 3141, 6000 | 41.88, 80.00 |
| 엔진 셀 변경 직후 | 4571, 4570 | 60.95, 80.00 |
| Undo 스냅샷 복원 | 3141, 6000 | 41.88, 80.00 |
| Redo 스냅샷 복원 | 4571, 4570 | 60.95, 60.93 |
| HWP 인코딩 사본 재열기 | 4571, 4570 | 60.95, 60.93 |

독립 엔진 진단이 이전 Win32 실험의 핵심인 최초 적용의 둘째 행 80.00 DIP 잔류를 재현했다. 이전 Win32의 41.88 DIP와 이번 엔진 단독의 60.93 DIP는 다른 결과이며, 엔진 단독은 행 높이 한 축만 변경했다. 선언 높이 필드는 상태 간 그대로였고 최초 적용 모델은 이미 의도한 합계를 보존한다. 차이는 최초 적용의 파생 조판에서 관측된다.

고정 소스에서 `resize_table_cells_by_cell_path_native`는 직속 표를 `resize_table_cells_native`로 보내 셀 모델 변경, 너비 변경 셀 재흐름, 구역 재합성과 조건부 페이지 조판을 수행한다. `restore_snapshot_native`는 `rebuild_derived_state`에서 측정 표·구역 캐시와 페이지 트리 캐시를 지우고 다시 조판한다. 어느 개별 캐시가 원인인지는 이 실험만으로 구분할 수 없다. 다음 검사는 높이만 바뀐 셀의 표 측정 및 페이지 트리 무효화 지점을 각각 관측해 어떤 재계산이 필요한지 분리하고, 새 상태에서 Win32 최초 적용·Undo/Redo·같은 형식 Save As 재열기까지 화면과 모델을 비교하는 것이다.

```powershell
$o = 'build/rhwp-wrap/nr15-g042-hwp-probe'
& "$o/seed.exe"
& "$o/probe.exe" "$o/input.hwp"
git diff --check
```

같은 폴더의 `seed.rs`와 `probe.rs`가 재현 소스다. 진단기 종료 코드 0은 원시 모델 비교 단언의 통과를 뜻한다. 출력은 `immediate/redo=false, redo/reopened=true`였다. 입력 SHA-256은 `814db873229bf0dc51337629d1384a11f8b7bef68a9cd8b7e189b8bdefcbb512`, `probe.log`는 `059a88d094ed6a43febe4c12d0ff0d43c2a8b32b244b34511a66dac02b700dc6`이다.

HWP 제한과 HWPX 제품 경로를 유지했다. 이 회차에서는 Win32 대화상자 재검증과 HWPX 재실행을 하지 않았다.
