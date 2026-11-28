# NR-26 123차 A021 첫 본문 행의 실제 HWPX 방출

121차 빈 영역 보정판을 정규 259 기반의 별도 Windows GNU 사본 두 개로 복제했다. 이전 저장·재개방 결과와 같은 합성 두 구역 HWPX를 사용했다. 두 새 패치는 별도로 적용했다. [121차 미소비 경계](nr-26-batch121-a021-emission.md)

진단 사본의 실제 1건은 종료 101이었다. 대상 구역 진입에서 첫 문단 포인터와 선언 템플릿의 `pending=true`를 기록했다. 첫 문단의 행을 실제로 선택하는 시점에는 템플릿 플래그가 이미 `false`였다. 문단 포인터, 저장한 행, 축 사전 보정과 최종 선택 행이 모두 동일했다. 일반 축·원본 범위와 행 상태 검사는 이 표적에서 통과했다.

보정 사본은 템플릿 소비와 별개로 해당 구역의 첫 직속 본문 호출을 명시한다. 포인터, 깊이, 원본 권한·축 및 최종 행 검사와 일회성 소비는 유지했다. 세 exact가 실제 1건씩, 모두 종료 0이었다.

| 표적 | 확인 범위 |
| --- | --- |
| `a021_scoped_native_writer_saves_and_reopens_one_source_row` | 직접 빈 머리말과 꼬리말 각각을 실제 writer로 만든 HWPX로 저장하고 공식 파서로 재열었다. 원본 행과 vpos, Screen 및 두 가지 strict layout 대조가 모두 일치했다. |
| `a021_scoped_native_writer_rejects_outside_scope` | 허용 구조를 벗어난 합성 입력의 거절을 확인했다. |
| `a021_final_hwpx_writer_input_preserves_blank_story_delta` | 기존 원본·행·오프셋·리소스와 역변환 대조를 통과했다. |

진단 패치 SHA-256 `1a65d328a074cc546b33c3a07a146fbdb69a93b7608eb1d5df780c24199a7dd6`, 봉인 EXE `02015a633366fffc25c75e221a8584b93ee591417f13e1074485a4095bde171d`. 보정 패치 SHA-256 `87158095780a59b7fd4de5aa43cc01be92171661061bded24a0acf411ecfa396`, 봉인 EXE `e7836449745181e452423f7ff422b73c73c2fe163d19fc4a59c16105520c9106`.

원시 `build/nr26/preserved-batch123-a021`의 두 `actual/results.json` SHA-256은 `2ca1a4512538e6b79efdf40e4761e8e72105c946e912897da9b656f88bc6ec9e`, `b834792ed1d58accfa1db0f47722797c4e8f4891d19d266d0524dcfc0a0dea8d`다. 합성 입력을 별도 writer로 저장하는 격리 실험까지 검증했다. 제품의 A021 검토 사본·Undo, 사용자가 저장하는 일반 사본, 실제 원본 바인딩은 후속 시험 범위다.
