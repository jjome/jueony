# NR-17 G106 공식 257의 양수 오프셋 저장 범위

기준 cb53826188bd14ac020b1745167634f6f68eedb8. 체크리스트 G106의 범위는 한 쪽·한 단의 인접 통째 표, 실제 문단 흐름과 명시 양수 오프셋이다. 빈 host의 양수 LINE_SEG 캐시를 명시 간격으로 해석하지 않는 범위는 기존 nr-17-g106-positive-table-origin.md에 있다. 왼쪽 캡션과 +1000 HWPUNIT의 HWP/HWPX 첫 저장·재열기·두 번째 저장은 기존 nr-17-g106-left-caption-8af12466.md의 공식 257 래퍼에서 통과했다. 31차 G105 Shell의 양·음수 HWP 결과는 nr-17-g105-batch31-shell-0a2421af8.md에 있다.

기존 행렬 폴더를 찾지 못해 이전 왼쪽 캡션 검수의 읽기 전용 257 래퍼 overlap-tail.exe SHA256 3A3690D11F7E2085CD485AC95D27788066CED268164105EB420D3F113E36F75B로 위·아래·오른쪽 HWP/HWPX 합성 입력과 기대 사본 12개를 전용 폴더에 생성했다. n001_caption_direction_matrix_preserves_same_format_ownership 1건 통과. 위·아래·오른쪽의 원시 렌더, 표·캡션 위치, 소유 및 UTF-16 시작을 wrapper.log에, 생성물 전체 SHA256을 matrix-before.json과 matrix-after.json에 기록했다.

35차 소스 83396f2fd0e2befa9575ca57f0716c3f116af908의 공식 257 isolated-app-tests.exe SHA256 E07B5A6C33280B18267E8670C211A9120E6BE6D17C597A74B0B99AA6BA2E9CF0을 재사용했다. window::window_tabs_test::n001_captioned_overlap_shell_save_both_formats --exact --ignored --test-threads=1 --nocapture 실제 격리 실행은 종료 0, 1개 통과, 6.25초였다. 6개 조합 모두 Shell 취소·승인, 동형식 재열기, 캡션 소유, 원본 파일 ID·바이트와 Undo를 확인했다. 저장 SHA256 6개 모두 래퍼 출력과 일치했으며 앱의 캐럿 행 시작은 [0, 54, 107, 161, 214, 267, 321]이었다. 같은 35차 EXE의 G105 양·음수 Shell도 종료 0이며 31차 저장 지문과 일치했다.

첫 두 행렬 호출은 바깥 하니스가 종료 0이었지만 격리 자식이 ignored 시험을 건너뛰었다. 기존 JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD=1 진입법을 쓰고 여섯 케이스 출력까지 강제 확인해 matrix-direct.stdout.log만 실제 결과로 기록했다. EXE 두 개와 시료 12개는 실행 전후 지문 일치. 전용 build/g106-batch35에 실행 스크립트, 로그, 폐기 프로필이 있다.

기존 자료와 합쳐 스코프 내 양수 오프셋 정상 저장 기준은 충족한다. 현 회차에서는 한글 독립 재저장, 음수 전체 지원, 다단·분할 표·불명확 원점 등 복합 N001을 검증하지 않았다. 전체 링크, 제품·패치 수정은 없었다.
