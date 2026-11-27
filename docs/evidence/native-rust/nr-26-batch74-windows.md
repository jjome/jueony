# NR-26 74차 Windows 실행 근거

실행 소스와 대조하여 로컬 `main`에 HWPX 개요 가져오기 `ddf8d540c`, 늦은 읽기 취소 시험 `c337d1c7c`, 보호된 누름틀 선택 제외 `912250dd3`를 반영했다. N029 상세 비교의 굵기 이벤트 단언은 통과했다. 요약은 CRLF로 반환되며 최종 단언의 기대 문자열은 LF였다. 해당 후보는 같은 시험의 재실행까지 보류한다. 작업 저장소 `build/nr26/preserved-batch74-verification`에 검증 파일 107개를 지문 대조 후 보관했다.

기준 `9f345a7db7af593992f5539130c0ee1b42105fc1`, 실행 동결 `c029678b1aa99ac924493160227b2e6efb8102ec`, 트리 `ac7a5c7ff26bf9d38fd4f1b0a60bbce346ccd439`, 아카이브 SHA-256 `AAC71C54E926E48738CD25CA7BA3AE491BD77793706E50DE4EC406674B067F2A`. 이전 c37a 준비본은 별도 보존했다. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 73차 캐시는 독립 사본을 사용했다. 격리·일반 전체 타입, 공식 래퍼, 격리 앱 단일 링크와 일반 앱, 상위 OS runner 모두 exit 0이었다. 소스는 변경하지 않았다.

| 개별 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 3 | 0 |
| 일반 앱 | 1 | 1 |
| 공식 래퍼 | 5 | 0 |
| 합계 | 9 | 1 |

- N011 HWP 및 HWPX 정규 가져오기, HWPX 원시 머리 10개 왕복, 기존 NFC·다음 스타일 HWND가 통과했다.
- N016 보호 셀 누름틀 및 겹치는 루트 셀의 선택 출처 거절과 기존 직접 셀 보기 양형식이 통과했다. HWND 부모와 자식은 각각 한 건 통과했다.
- N031 활성 구역 seed 루프백을 명시적 `--exact --ignored`로 한 건 실행해 통과했다. 합성 폐기 프로필과 로컬 루프백만 사용했다.
- N029 현재 이력 이동은 통과했다. 일반 `history_summary_reports_verified_weight_alongside_text_change`는 `window_history_summary.rs:772`에서 본문과 함께 기대한 대표 굵기 문구가 없어 exit 101. 최초 원시 SHA-256 `A318A5589EC0C119F68367B0F41F4B3D4D7F863C1002F6B82013E618D6907252`.

원시 `build/nr26/batch74`. FQN·명령·실제 건수·종료·로그 지문의 `results.json` SHA-256 `17104C797F9598824AC2C84BD80ACD84A2199E3B9E67170AABBDB264ADD947B7`. 격리 EXE `78084831DC5040CA410C7546F35365E853D33CF6B8CD419A7583D1689A19BBBD`, 격리 타입 로그 `0ACCCC1E3653A926CE8F20B1230D7E36587FFFC5825E4EB09FCA044F487FEAD5`, 일반 타입 로그 `B8F2E002865304E6953221B03A14FFE33FBA0B74934FF8012894E0851D0CBE83`. 시료 26개와 이전 릴리스 ZIP을 포함한 보존 목록 3,453개의 전후 지문이 같았다. 운영 파일·설치·계정·원격은 사용하지 않았다.
