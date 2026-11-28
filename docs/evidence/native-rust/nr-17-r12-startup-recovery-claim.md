# NR-17 R12 같은 복구 초안의 동시 복구 재현

정규 259 `41f7050456583572`의 122차 시험 전용 사본에서 하나의 합성 초안을 만드는 폐기 작업공간을 사용했다. 실행 계획 SHA-256 `002666d9eff0bebfe3abe21bbd2becffbdee7d6b3dda028f58e9c3d19dfb6e92`. 최초 빌드는 격리 앱 테스트가 사용하는 루프백 기능 플래그가 빠져 중단됐다. 같은 소스에 두 플래그를 사용해 빌드하고 승인된 private desktop에서 각 표적을 실행했다.

`r12_second_process_cannot_restore_an_owned_startup_draft`는 실제 1건, 종료 101이었다. HWP·HWPX 모두 첫 프로세스가 복구하고 계속 열린 상태에서 두 번째 프로세스가 같은 초안을 복구했다. 서로 다른 PID, 각 프로세스에 속한 확인 창, 같은 초안 ID와 동일한 내용 SHA-256, 두 실제 복구 결과를 대조한 뒤 중복 방지 단언에 도달했다. 원본 초안 파일의 바이트는 유지됐다.

다음 세 대조는 실제 1건씩, 모두 종료 0이었다. 취소 뒤 새 프로세스 재시도, 정상 종료 뒤 재시도, 기존 강제 종료 뒤 복구가 모두 가능했다. 다음 구현은 확인 창과 복구 문서 수명에 같은 초안의 소유권을 연결하고, 이 세 대조 및 다른 초안에 대한 별도 소유를 함께 검증한다.

봉인 EXE SHA-256 `fa1f0136f733c4e39c6c12edb81fd4464e0a589c50ee1017959d2768caaa0f6b`. 원시 `build/nr26/preserved-batch122-recovery`의 `actual/results.json` SHA-256 `e737e480542315fd317c97be79a4cf34f0e382eeb05d65a57c94ba05b57d606a`. 122차 지정 8건 중 7건이 통과했고 나머지 1건은 이 결함을 재현했다. 최종 영수증 SHA-256 `772baa2ba3ce18a3b2f69a5aafd79085e3bb3c3c51717f52cc7b58a3c46ec89d`. [N038 제품 통과](nr-23-n038-center-cell-recording.md) · [R12 업무 기록 창 통과](nr-23-r12-macro-library-session.md)

## 124차 제품 교정과 재실행 6/6

시작 복구와 복구 관리자에서 초안별 Windows 파일 핸들을 획득한 뒤 읽는다. 확인 창에서 승인하면 핸들이 복구 탭으로 이동한다. 저장 실패 뒤 활성 문서를 다른 탭으로 바꿔도 복구 탭이 핸들을 유지한다. 관리자의 폐기도 같은 초안의 소유 여부를 검사한다. 안정적인 초안 ID로 점유 파일을 만들고 Windows의 `CREATE_NEW`와 `DELETE_ON_CLOSE`로 수명을 제한한다. 같은 이름의 기존 파일은 열거나 지우지 않는다. 첫 124차 후보에서는 핸들이 닫힌 뒤 빈 파일이 남아 강제 종료 체크포인트 대조에 실패했다. [124차 최초 결과](nr-26-batch124-recovery-and-story.md)

정규 259에서 교정본으로 동일 표적 6건을 다시 실행했다. 모두 각각 실제 1건, 종료 0이었다.

| 실기 범위 | 확인 결과 |
| --- | --- |
| `r12_second_process_cannot_restore_an_owned_startup_draft` | HWP·HWPX 모두 같은 초안 지문의 두 프로세스 중 첫 프로세스만 확인 창과 문서를 열었다. 첫 프로세스의 저장 실패와 탭 보류 뒤 두 번째 프로세스에 복구 확인 창이 나타나지 않았다. |
| `r12_cancelling_startup_recovery_allows_a_fresh_process_to_restore` | 두 형식에서 취소 후 새 프로세스로 재복구했다. |
| `r12_normal_process_exit_allows_startup_recovery_retry` | 두 형식에서 정상 종료 후 새 프로세스로 재복구했다. |
| `forced_editor_exit_restores_both_native_formats` | 강제 종료 후 실제 자식 8회로 두 형식의 복구·사본 저장·재열기를 완료했다. 기존 체크포인트 파일 목록과 바이트는 시험 전후 동일했다. |
| `startup_skips_an_owned_draft_without_blocking_another_draft` | 점유 중인 초안과 독립 초안을 구분했다. |
| `native_discard_leaves_claimed_recovery_draft_untouched` | 복구 관리자가 점유 중인 초안의 폐기를 거절했고 내용이 유지됐다. |

| 확인 파일 | 지문 |
| --- | --- |
| 봉인 소스 | 커밋 `bcb9e5abd96b67dca0fee13ddf24fcce9a63fa00`, 트리 `348ad1264603e65a1464e79d329b7d5a9baf80b8` |
| 봉인 EXE SHA-256 | `a562b842a1e05bb780c9ec681d9fa524ba9b18ec4d7f62cca3c258a03d1655ee` |
| 소스 영수증 SHA-256 | `78281f16475351f7fae5cec7fce189107e555e52f3f13ca17f06feb1a9d60070` |
| `actual/results.json` SHA-256 | `9f6013d6d5a7ff5df06b3122de27fbe20235b6ec6f41c914ebb1ed946bf84789` |

원시 결과는 격리 작업 트리 `build/nr26/batch124-r12-claim-lifetime/r12`에 있다. 편집기 소스 9개의 Git blob을 봉인 트리와 대조해 통합했다. R12의 전체 입력·읽기 지원 및 N043의 전체 복구·충돌 조합은 체크리스트에 남아 있다.
