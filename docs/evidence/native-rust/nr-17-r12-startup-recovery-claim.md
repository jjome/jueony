# NR-17 R12 같은 복구 초안의 동시 복구 재현

정규 259 `41f7050456583572`의 122차 시험 전용 사본에서 하나의 합성 초안을 만드는 폐기 작업공간을 사용했다. 실행 계획 SHA-256 `002666d9eff0bebfe3abe21bbd2becffbdee7d6b3dda028f58e9c3d19dfb6e92`. 최초 빌드는 격리 앱 테스트가 사용하는 루프백 기능 플래그가 빠져 중단됐다. 같은 소스에 두 플래그를 사용해 빌드하고 승인된 private desktop에서 각 표적을 실행했다.

`r12_second_process_cannot_restore_an_owned_startup_draft`는 실제 1건, 종료 101이었다. HWP·HWPX 모두 첫 프로세스가 복구하고 계속 열린 상태에서 두 번째 프로세스가 같은 초안을 복구했다. 서로 다른 PID, 각 프로세스에 속한 확인 창, 같은 초안 ID와 동일한 내용 SHA-256, 두 실제 복구 결과를 대조한 뒤 중복 방지 단언에 도달했다. 원본 초안 파일의 바이트는 유지됐다.

다음 세 대조는 실제 1건씩, 모두 종료 0이었다. 취소 뒤 새 프로세스 재시도, 정상 종료 뒤 재시도, 기존 강제 종료 뒤 복구가 모두 가능했다. 다음 구현은 확인 창과 복구 문서 수명에 같은 초안의 소유권을 연결하고, 이 세 대조 및 다른 초안에 대한 별도 소유를 함께 검증한다.

봉인 EXE SHA-256 `fa1f0136f733c4e39c6c12edb81fd4464e0a589c50ee1017959d2768caaa0f6b`. 원시 `build/nr26/preserved-batch122-recovery`의 `actual/results.json` SHA-256 `e737e480542315fd317c97be79a4cf34f0e382eeb05d65a57c94ba05b57d606a`. 122차 지정 8건 중 7건이 통과했고 나머지 1건은 이 결함을 재현했다. 최종 영수증 SHA-256 `772baa2ba3ce18a3b2f69a5aafd79085e3bb3c3c51717f52cc7b58a3c46ec89d`. [N038 제품 통과](nr-23-n038-center-cell-recording.md) · [R12 업무 기록 창 통과](nr-23-r12-macro-library-session.md)
