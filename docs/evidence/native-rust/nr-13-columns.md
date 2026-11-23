# NR-13 · A040 구역 다단

`section_columns(section)`와 `set_section_columns(section, count, gap)`는 한 구역의 동일 너비, 왼쪽에서 오른쪽으로 진행하는 일반 단을 읽고 설정한다. 구역 번호는 0부터 시작하고 간격은 HWPUNIT이다. 단이 하나일 때 입력 간격은 0이다. 같은 설정은 `Ok(false)`를 반환한다. 변경 시 원래 용지와 여백, 리소스, 다른 구역을 검증한다.

Windows GNU 테스트에서 단 수와 간격을 두 형식으로 저장·재열기하고 오른쪽 단에 실제 본문이 있는지 확인했다. 단일 단으로 복귀, 인접 구역 쪽 레이아웃, 잘못된 간격 입력 시 바이트 보존도 검사했다. [쪽 나누기 검증](nr-13-page-break.md)의 직접 빌드 방식으로 전용 테스트 1개와 전체 래퍼 테스트 44개가 통과했다. 로그는 `build/rhwp-wrap/nr-13-columns-cache.log` 및 `build/rhwp-wrap/nr-13-wrapper-all-columns-cache.log`에 있다.

대상은 첫 문단에 단 정의가 하나 있고 일반 본문만 있는 가로쓰기 구역이다. 비균등 단, 단 구분선 편집, 편집기 연결과 독립 한글 비교는 후속 범위다.
