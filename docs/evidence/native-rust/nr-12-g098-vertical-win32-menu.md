# G098 Win32 행 편집 메뉴와 저장 재열기

기준 9709a8278485f0fb43b172d80a2184d6a2a8d677. 이전 G098 래퍼 검사의 합성 2×2 HWP/HWPX 파일을 고정 시료로 사용했다. 왼쪽 열은 4800 HWPUNIT의 세로 병합, 오른쪽의 독립 행 높이는 2000, 2800 HWPUNIT다. 엔진 51a97fdb577378f1과 기존 Windows GNU Rust 1.93.1 오프라인 캐시를 썼다.

격리 데스크톱 실제 HWND에서 셀 클릭·메뉴 WM_COMMAND와 Ctrl+Z/Y 키 메시지를 실행했다. HWP/HWPX에서는 둘째 행의 오른쪽 셀에서 선택 행 삭제, HWPX에서는 같은 셀에서 위에 행 넣기를 검증했다. 첫째 행으로 대상이 이동하면 삭제와 위 삽입에서 편집 버전 및 셀 배치가 보존됐다. HWP의 병합 행 삽입도 무변경이었다. 표 원점 및 폭, 렌더된 셀과 병합 영역의 수·좌표, 높이(삭제 2000 / 삽입 7600 HWPUNIT), Ctrl+Z 한 번과 Ctrl+Y, 원본 파일 바이트 보존을 확인했다. 다른 이름 저장은 같은 미리보기의 저장 서비스로 실행했고 별도 리더로 재열어 셀 내용과 표 프레임을 비교했다.

오프라인 전용 빌드 스크립트 build/rhwp-wrap/g098/run-g098-window.ps1. 동일 바이너리의 g098-window.exe native_g098_vertical_rows --test-threads=1 --nocapture 1건 통과(g098-window.log). g098-window.exe native_delete_table_strips --test-threads=1 --nocapture 1건 통과(g098-window-regression.log). 후자는 일반 표, F5 다중 범위, 중첩 및 기존 미지원 구조의 회귀다. 실제 사용자 데스크톱, 저장 대화상자 자체, Agent wire와 A051은 검증 범위 밖이다.
