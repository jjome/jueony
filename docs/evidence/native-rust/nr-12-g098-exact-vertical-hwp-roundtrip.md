# G098 한 쪽 수직 병합 HWP 행 삭제

기준 c63c4bb202eeaaa67e7da92222f5e5828030a5e1. 고정 엔진 51a97fdb577378f1과 Windows GNU Rust 1.93.1 오프라인 캐시 사용. HWPX의 기존 정확 높이 조건을 HWP에도 적용한다. HWP는 추가로 한 구역, 개체 전용 루트 문단과 빈 나머지 문단, 임베디드 데이터 없음, 수평·수직 변위 0을 요구한다. 기존 원시 섹션 재구축, 편집 전후 격자, 리소스 보존 및 오류 롤백을 유지한다.

합성 표에서 두 독립 셀 높이는 2000과 2800 HWPUNIT이며 병합 셀·표 높이 4800과 일치한다. 아래 행 삭제 후 두 셀과 표의 저장 높이는 2000이다. HWP/HWPX 각각에서 실제 페이지 표 원점 (117.16, 136.04) DIP와 폭 559.39 DIP가 유지되고 높이는 64.00→26.67 DIP로 바뀌었다. 저장 전후의 전체 페이지 투영은 동일하다. 생존 셀의 소유 주소와 한글·보조 평면 문자를 비교했다. 위 행 삭제 및 HWP에 양수 세로 변위를 준 경우는 거절하며 각 호출 전후 인코딩 바이트가 같다. 체크포인트 복원·재적용의 인코딩 바이트도 일치한다.

격리 worktree에서 build/rhwp-wrap/g098/run.ps1로 빌드하고 wrapper.exe table_rows::tests --nocapture --test-threads=1 실행. hwp-final.log에서 5건 통과. 같은 합성 HWP 시료를 파일로 내보내 Windows 앱 서비스 진입점으로 open_file→delete_table_strip→save_new_file→별도 인스턴스 open_file을 실행했다. 새 파일의 표 좌표 및 두 생존 셀, 원본 파일 바이트와 한 번의 Undo/Redo를 확인했다. 무시 경로의 hwp-app-probe.rs와 run-hwp-app.ps1을 사용했고 hwp-app.log에서 1건 통과했다. G098_SOURCE는 같은 폴더의 roundtrip-source.hwp를 사용한다. 실제 HWND 조작, 다른 병합 형태, 행 삽입, G042는 이번 범위 밖이다.
