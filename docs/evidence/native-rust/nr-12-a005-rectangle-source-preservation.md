# A005 단순 2×2 사각 병합

기준 f23ddfe0. 네이티브 수동 표 병합은 같은 표의 선택만 domain edit_table_span 및 래퍼의 사전 계획·원자 편집으로 전달한다. 현재 표는 단순 그리드이며 한 페이지에서 모두 보일 때만 받을 수 있다. 좌표 역순은 사용자 셀 선택에서 정규화되며 래퍼의 직접 호출에는 정렬된 범위가 필요하다. 양쪽 시간의 표/다른 문단·구역·자료 레코드를 대조한다. 레거시 A005 문서에는 Agent merge_table_cells가 있으나 조사한 네이티브 Agent 모듈에는 사각 병합과 연결된 별도 승인 경로가 없었다. 타입·메뉴·엔진 패치를 변경하지 않았다.

공식 255패치 엔진 14adbbf83c779371 오프라인 캐시에서 build/rhwp-wrap/g098/build-a005-rectangle.ps1 실행. a005-rectangle.exe rhwp::table_spans::tests --test-threads=1 --nocapture 2건 통과(a005-rectangle-final.log). HWP/HWPX의 단순 2×2에서 대표 좌표 (0,0), 2×2 span, 전체 치수 및 네 원문 문단을 저장·재열기 뒤 확인했다. 이미 병합된 표, 범위 밖·역순·단일 좌표의 직접 호출은 원본 바이트를 보존하며 거절했다. 래퍼 체크포인트 하나로 병합 전 인코딩을 복원했다. 같은 길이의 이웃 표 손상 주입은 실제 반환 오류 및 원복을 확인했다.

기존 f186ac57 사전 통합 바이너리 a050-f186.exe의 native_hwpx_rectangle_merge_preserves_other_tables_and_rejects_stale_owners --include-ignored --test-threads=1 --nocapture 1건 통과(a005-existing-win32.log). 해당 테스트 파일과 래퍼 표 span 파일은 f23ddfe0까지 동일했다. 이 기존 HWPX 실제 창 검사에서는 다른 표, 오래된 선택, 역선택, 단일 Undo를 확인했다. 최신 기준 Win32 재빌드, HWP HWND, 여러 쪽/넘치는 문단의 전용 시료와 네이티브 Agent 사각 병합은 미실행이다.
