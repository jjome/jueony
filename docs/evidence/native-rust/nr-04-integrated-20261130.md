# NR-04 Windows 입력·클립보드 통합 검수

2026-11-30 KST에 검증 브랜치 `454dff6f1`의 변경을 `codex/native-implementation-first`에 `439180ddb`로 통합했다. 기존 구현 브랜치에 있던 window 변경을 유지하면서 검증한 변경을 모두 적용했다.

| 검수 | 결과 |
| --- | --- |
| 통합 소스 Windows 빌드, 엔진 `d92435920afca0e9` | 성공 |
| Windows TextStore 잠금, TSF 조합 취소, 포커스·탭 이동, HWP·HWPX 전체 선택 및 역방향 붙여넣기 | 통합 소스에서 17/17 통과 |
| Microsoft 한국어 두벌식 및 독립 프로세스 클립보드 | 별도 봉인 소스에서 통과 |

실제 입력과 독립 클립보드는 앞선 [IME 검수](nr-04-ime-snapshot-20261130.md)와 [관리자 재실행 검수](nr-04-private-clipboard-20261130.md)에 기록돼 있다. 통합본에서는 관리자 실행이나 데스크톱 전환 없이 대표 회귀를 재실행했다. 검증 작업트리 `build/nr26/nr04-integrated-439180dd`에 결과와 영수증을 보존하고 임시 앱 소스를 정리했다.
