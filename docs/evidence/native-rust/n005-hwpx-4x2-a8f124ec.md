# NR-12 / NR-21 N005 HWPX 4×2 셀 분할

별도 후보의 기준은 HWP 전용 `a8f124ec5a029a3843650bd1d201154d343be221`이다. 35차 후보의 ref와 근거는 그대로다.

HWPX 기존 단일 표·한 구역·한 쪽 평면 비병합 셀에서 4×2를 허용한다. HWP 4×2와 같이 위 정렬이며 폭이 2, 높이가 4로 정확히 나뉘어야 한다. 전체 격자 비교는 기존 경계 허용치를 사용한다. HWPX는 적용을 확정하기 전에 같은 형식으로 저장하고 재열어 셀·병합 주소, 저장 높이·폭, 모든 셀 문단의 원문 및 페이지 투영을 대조한다. 편집 전후 비교는 기술한 셀, 이웃과 원문 렌더 서식을 보존하며 실패 시 기존 원자 편집으로 되돌린다. 수동 입력과 Agent 메뉴 1831을 같은 래퍼 검사에 연결했다. 다른 격자 형태는 추가하지 않았다.

공식 257패치 `ccf528d99a449241` 18차 읽기 전용 캐시와 Windows GNU 1.93.1로 래퍼 메타데이터 검사와 단일 시험기 링크를 실행했다. 컴파일러·링커 경합이 없는 시점에 시작했다. 앱 컴파일, HWND 실행 및 한글은 미실행이다.

```powershell
pwsh -NoProfile -File build/n005-hwpx-4x2/check.ps1 -Link
$exe = 'build/n005-hwpx-4x2/subdivision.exe'
& $exe --exact rhwp::cell_subdivision::tests::hwpx_four_by_two_preserves_grid_and_round_trips --test-threads=1
& $exe --exact rhwp::cell_subdivision::tests::four_by_two_rejects_uneven_tracks_in_both_formats --test-threads=1
& $exe --exact rhwp::cell_subdivision::tests::hwp_four_by_two_preserves_grid_and_round_trips --test-threads=1
& $exe 'rhwp::cell_subdivision::tests::' --test-threads=1
```

두 형식의 양성 및 치수 음성 exact 3건과 이를 포함한 전체 분할 회귀 12건 통과, 종료 코드 0. 직접 굵게 서식 시료의 첫 칸 원문·경계·이웃 및 저장 재열기, 정상 적용 뒤 체크포인트 원복과 두 형식의 나머지 있는 치수 거절 뒤 바이트·레이아웃 불변을 확인했다. HWPX 재열기에서 생성 순번이 바뀐 이웃 XML 문단 ID는 기존 테스트의 정확한 1→2 대조를 유지한다.

로그 SHA-256은 `exact.log` `1c6edd5dabfc4296f788e33117f253d55b5e6db1373178992901773aa79f7885`, `tests.log` `cd17c3a8a15caf492c6f4da74ab4fc7fc0eeed4c8dbf941d0eb5ce6dbd499bf9`이다.
