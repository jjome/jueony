# N035 설치본 HWP·HWPX 다중 선택과 수동 검색

근거 기준 `903c32dc8c13a1859064cb22cfea4a75fc874138`. 설치 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, GUI SHA-256 `d44455ac601c85703b39251dd6f2cbd2eb4f56c53576d45490877ecb44e0e2d2`. 기존 HWP 101과 HWPX 202의 지문을 이전 기록과 대조했다. [HWP 시료](nr-25-26b3b61d-installed-n035-hwp-auto-refresh.md) · [HWPX 시료](nr-25-35d8c0c0-installed-n035-auto-refresh.md)

기존 `Verify-NativeInstalledLocalMenuEntry.ps1`의 폐기 Known Folder 확인과 소유 창 구동을 재사용했다. 검사 전용 스크립트는 합성 업무 하나에 연결 폴더 하나를 두고, 다중 선택 목록에 정확히 두 행이 있으며 선택 수도 2임을 확인했다. 설치 편집기의 인용문 선택 창에서 `갱신근거`를 한 번 검색했다. 결과는 정확히 두 건이었다. 각 결과에서 실제 원본 미리보기를 열어 읽기 전용 상태를 확인했고 문단 전체가 각각 `갱신근거 수량 101`과 `갱신근거 수량 202`였다.

인용 승인 전에 취소해 창이 닫혔다. 모델 요청·전송 확인·응답·키 저장 창과 자격증명 디렉터리는 관찰되지 않았다. 편집기 및 검증 명령은 종료 코드 0을 반환했다. 두 원본, 두 연결 사본, 편집기 작업 사본, 합성 업무의 전후 SHA-256이 일치했다. 이 검사는 수동 검색 경계에 한정했고 반복 갱신, 외부 호출, 성능 측정 및 새 빌드는 수행하지 않았다.

원시 자료는 `build/n035-mixed-26b3b61d`에 있다. `probe.ps1` SHA-256은 `9f3379b2858f0db9850eadcafdb19c78da9a34dd3ada9e4135b7dfa0c3a2bf73`, `installed.log`는 `de3602e67768441e0b213f67bc76c0a097b383801640ba9eaf8892e35dea49d4`이다. 검수기 인자는 기존 HWPX 검증 명령과 같으며, `-Documents`에 HWP 101 및 HWPX 202를 넘기고 갱신 인자는 생략한다.
