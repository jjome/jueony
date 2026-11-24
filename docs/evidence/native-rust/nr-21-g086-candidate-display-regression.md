# NR-21 G086 후보 표시 및 대상 경계

기준 `fbd33d5a3342c93faef14d45bd8d5cd6a8c4b73c`. 기존 합성 후보 진입점과 독립 Win32 승인 큐 하니스를 사용한다. 정확히 동일한 후보는 검토 전에 거절한다. 표시·전송·편집 승인 계약을 추가로 바꾸지 않았다.

실제 비교 입력란을 읽어 후보 제목의 순서와 교체 문자열의 끝까지 확인한다. 세 번째 후보에는 한글과 보조 평면 이모지가 섞인 긴 문자열을 넣고, 적용 확인에서는 두 번째 후보의 문구를 확인한다. 승인 완료 뒤 동일 내용의 별도 문서 탭으로 옮기거나 표가 있는 본문을 대상으로 삼으면 적용할 수 없다.

재현 필터는 Windows GNU 타깃에서 `native-isolated-desktop-tests,model-loopback-tests`를 활성화한 다음 `native_agent_local_candidate_review`와 `native_agent_review_queue_integration`을 각각 `--ignored --nocapture`로 실행한다. 외부 모델, 실사용 데이터와 정규 메뉴는 검증 범위 밖이다.

최종 `build/rhwp-wrap/n045-app/g086-final-tests.exe`에서 후보 16개 사례와 기존 승인 큐 16개가 통과했다. 초기 보호 셀 fixture는 실제 셀을 선택하지 않아 모달에서 대기했으며, 실제 셀 클릭으로 수정한 최종 실행만 통과로 집계했다.

- `g086-final-app.log` SHA-256 `58e14f9a78c4a2587a49cf5448cb0de07f5813ca329eba6d6ef5866dbad82709`
- `g086-final-queue.log` SHA-256 `27590da57f7ab773b90c8ccebec61bd189048b5cc31ba2cd9f7b4498937ab416`
