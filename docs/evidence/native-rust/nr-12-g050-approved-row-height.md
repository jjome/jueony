# NR-12 G050 HWPX 승인 행 높이 실측

기준 `91c1a98150b035f789baae6d0211033f2dc5208d`. 1812의 HWPX 한 쪽 평면 2×2 표에서 현재 한 행에 적용한다. 설정 높이를 정수 HWPUNIT으로 반올림한 뒤 두 대상 셀의 표시 높이를 96 DIP 기준 0.05 DIP 미만 차이로 검증하고, 다른 행 높이 및 열 너비·가로 위치를 대조한다. 동형식 사본 재열기는 기존 전체 페이지 대조를 사용한다.

확인용 사본과 승인 후 실제 적용이 같은 엄격한 검사를 사용한다. 실제 높이가 다르면 편집 체크포인트를 복구하므로 새 리비전과 Undo 항목이 생기지 않는다. 메뉴는 실제 높이를 유지할 수 없음을 표시한다. 수동 G123의 치수 편집과 기존 HWP A033 계약에는 이 조건을 적용하지 않는다. 모델은 슬롯 0만 반환하며 요구 높이는 로컬에 남는다.

31.125 mm 입력은 8823 HWPUNIT과 117.64 DIP다. 승인 화면에 표기하는 저장값은 소수 셋째 자리에서 31.126 mm다. 합성 원본만 사용했다.

같은 HWPX에서 수동 포트의 진단 결과는 목표 117.64 DIP에 대해 공통 높이 여유가 들어간 마지막 행 153.64 DIP, 긴 내용 행 379.76 DIP였다. 첫 행에 여유분이 배정되지 않은 입력은 실제 높이가 목표와 일치했다. 승인 경로는 실제 불일치 사례를 거절한 뒤 바이트·화면·Undo가 원래 상태임을 확인했다.

Windows GNU Rust 1.93.1과 오프라인 256패치 엔진 `b6aa318a7e40efc6`를 재사용했다. 캐시 매니페스트 SHA256은 `ca6654888fff9d65314e87eddf42142c606d0b4a19554b7027b9d87d5822833a`다. 다음 표적은 이 작업트리의 `build/rhwp-wrap/a033-cell-bold`에서 `--nocapture --test-threads=1 --include-ignored`로 실행했다.

| 실행 | 결과 | 로그 SHA256 |
| --- | --- | --- |
| 오프라인 Windows 시험 바이너리 링크 | 종료 0 | `4bc8f362a9e5a735aa8269fa6e7018d2784240b0620e24fdee64184059da0a9b` |
| `g050-probe.exe` | 기존 rhwp-wrap 수동 포트 경유 여유분·긴 내용 실제 높이 재현 | `967b83407df1169370585315a01ed4c1bb32c1e12ddcd065c0963e38843c2f6e` |
| `window.exe g050_exact_height_rejects_slack_and_content_without_history` | 1 통과. 실제 레이아웃 검증 실패 시 양성 데이터 바이트·화면·이력 원복 | `6d70954796977868b7fb91438fd720c127ce13d66374b7d79aa849a0b9b9d358` |
| `window.exe a033_row_height_approval` | 1 통과. 양형식 저장·단일 Undo·이웃 서식과 가로 조판·업무 잠금·다른 편집기·오래된 리비전 거절 | `93204a5263c614d111c346cd3a2d4d4279536c4287ac7f6cd4470c165ea5ca2a` |
| `window.exe native_openai_a033_row_height_release_menu` | 1 통과. 격리 HWND·합성 loopback의 HWPX 31.125 mm 화면/재열기 일치 및 HWP 회귀. 승인·취소·날짜/모델 값 주입·다른 셀/탭·같은 바이트의 원본 교체·합성 TSF 조합 중 거절 | `bf775e187c49cfb3bc92232d773441c90c2347cd32a18d6d11d63183a152945d` |
| `window.exe native_hwpx_table_size_axes_match_saved_model_and_rendered_cells` | 1 통과. 기존 수동 HWPX G050 세 케이스 | `0fe2ba4533127b669dc96712f7c95d683089ab1c942860a6338f7986830ae898` |
| `window.exe native_table_cell_size_modal_guards_target_and_preserves_units_in_both_formats` | 1 통과. 기존 수동 G123 양형식 및 보호 | `3f81921777a04452317b600182fc6ad763510a58d21055e83b1a37539fc3d1a2` |
| `window.exe win32_menu_ids_match_only_genuine_menu_commands` | 1 통과 | `d97dd8bbda093b97bf85cedec07e6d6bf3920612d16b19d75583ef37ae6a115e` |

검증한 단일 행 G050은 마감 가능하다. 임의 크기 표·다중 행 모델·HWP 엄격 높이 보장, 독립 한글 앱, 실제 외부 모델, 물리 IME는 검증 범위 밖이다.
