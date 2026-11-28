# R12 131차 ModelJob 이동과 취소 흐름 비교

정규 260 `ed7cf5317d29dd09`에서 같은 시험 소스와 합성 로컬 서버를 사용했다. 기준 `38e6446152eafe86dcbd361620cd5f49a3766160`의 두 시험 소스에 전송 로그와 새 문서 ID 검사를 같이 적용했다. 후보에서만 `model_job.rs`와 `window.rs`의 호출 위치를 옮겼다. 두 소스 차이의 패치 ID는 `cd7c55c30f2ae484bab52b9389d2f6911c7e429f`다. [120차 최초 비교](nr-26-batch120-application.md)

| 표적 | 정규 대조 `6572c7546b0ec89cffcf739355f6791afd81d014` | ModelJob 후보 `979d730c3e751bb785b4059065a8395cf7f58194` |
| --- | --- | --- |
| 제한 호출과 취소 | 종료 101. HWP `cancel-wire`, 본문 2건, 취소 확인 후 2회차 응답 헤더 쓰기에서 `10054` | 종료 101. HWP `cancel-wire` 통과 뒤 `workspace-switch`, 본문 1건, 취소 확인 후 1회차 응답 헤더 쓰기에서 `10054` |
| 지연 응답과 다른 문서 신원 | 통과 | 통과 |
| N032 일반 메뉴의 읽기·재계획 | 편집 없이 통과 | 편집 없이 통과 |

각 사본에서 실제 3건을 실행해 2건이 통과했다. 오류는 서로 다른 취소 케이스에 있었고 둘 다 서버가 요청을 읽고 앱의 취소가 확인된 뒤 응답 헤더를 쓰는 단계였다. 실패 판단은 유지했다. 확인된 두 취소 흐름에 한정해 실행기의 예상 종료를 검사하고, 늦은 적용과 추가 호출 및 기존 편집 상태를 양쪽에서 다시 대조한다.

| 확인 파일 | 정규 대조 SHA-256 | ModelJob 후보 SHA-256 |
| --- | --- | --- |
| 봉인 EXE | `46b2d1406d1cd7fbdb316f44bf581dc5d0dd77eacca3a45a5a940c51a47c922e` | `a335a9cb33d5a119c0d5678a4bd7b1909e6d9d538db062cdf4a7a24f4e1123e8` |
| `actual/results.json` | `1afc9ce08c658c36b8571676e9935ee423dfed9f68fb01b22f838050531aca0c` | `41767b14a36d078ac3c43860ad708dfdd165440f7ebafb5e64b9dd1fb872ecdb` |

원시 `build/nr26/batch131-runtime/{stock,modeljob}/actual`에 있다. ModelJob 제품 변경은 재검수 범위다.
