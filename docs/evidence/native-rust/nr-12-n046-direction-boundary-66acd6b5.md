# N046 RTL 분리와 뒤따르는 LTR 북마크

기준 `66acd6b5`. 기존 N046 정적 왕복과 두 줄 붙여넣기 회귀에 더해, 라틴 문자와 히브리어가 섞인 RTL 문단에서 두 스크립트 사이에 문단 나누기를 실행했다. 별도의 LTR 문단에는 보조 평면 문자 바로 앞에 북마크를 넣었다. 생산 코드는 변경하지 않았다.

HWP·HWPX 모두 분리된 두 문단은 RTL, 뒤 문단은 LTR을 유지했다. 줄의 문자열과 캐럿은 논리 순서대로 분리됐고, 뒤 문단의 원래 텍스트와 북마크 이름·컨트롤·문자 바이트 위치는 같았다. 북마크와 문단의 구역 내 인덱스만 1에서 2로 이동했다. HWP의 RTL/LTR 비트 `0x04`/`0x08`, HWPX의 명시적 방향, 두 형식의 자동 간격 비트 `0x10`을 재열기에서 대조했다. RTL과 LTR 문단의 결합 요청은 거절됐고 인코딩이 유지됐다.

소형 도메인 하니스는 같은 편집기 세션에서 공개 `split_paragraph`가 하나의 리비전만 만들고 `undo` 한 번이 원래 인코딩 전체를 되돌리는 것을 확인했다. 추가 Undo는 `HistoryUnavailable`이었다. 변경 및 복원 스냅샷을 같은 형식으로 각각 재열었고 디스크 원본 바이트는 그대로였다.

256패치 엔진 `2d33cc40da36477e`를 읽기 전용으로 재사용했다. `build/rhwp-wrap/n046-direction-boundary`의 `run.ps1`은 `wrapper.exe --test-threads=1 --nocapture paragraph_direction_tests`를 실행한다. `JUEONY_N046_FIXTURE_OUTPUT`에 전용 출력 폴더를 지정하면 도메인 입력 `boundary.hwp` 및 `boundary.hwpx`를 함께 만든다. `domain.ps1`은 기존 정규 릴리스 라이브러리의 SHA-256을 확인한 뒤 소형 하니스만 링크한다. 두 링크의 산출물은 전용 경로에 있다.

래퍼 3건, 도메인 양형식 통과. 실제 Win32 키 입력·RTL 시각 이동과 외부 한글은 미실행이다.

probe-final.log SHA-256 ba88e75ae649a656ac09c458a9af1274723b8bfd7b52f061a9b6a4d200fd1da5.

domain.log SHA-256 c3830acebcf9c7449896729279b367f39d94784c64c6753761832c9e95efeb2b.
