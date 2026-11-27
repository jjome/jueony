# NR-26 73차 Windows 실행 근거

로컬 `main`의 읽기 제안 동의 검사 `15e5a0c2a`와 G091 F2 소유 증명 `23097f141`을 실행 소스와 대조했다. HWPX 개요 가져오기 및 이름 붙인 이력의 굵기 요약 후보는 최초 실패가 해소되기까지 보류한다. 작업 저장소 `build/nr26/preserved-batch73-verification`에 두 실패 로그를 포함한 검증 파일 111개를 지문을 확인해 보관했다.

승인 기준 `c6303e4bf`, 실행 소스 `2566efd6d2b012df0b40862584b5ccf3d203223d`, 트리 `24f1d788e4fc648c18ce88c5bb08cd940f7356d8`, 아카이브 SHA-256 `82E71FC804C2A7375F918953467125969FB8189B741E8869D048536A83E44DD2`. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 72차 캐시를 독립 디렉터리로 복사했다. 격리·일반 전체 타입, 공식 래퍼, 격리 앱 단일 링크, 일반 앱과 상위 runner는 exit 0. 개별 실패 두 건은 아래에 기록했다. 소스 변경은 없었다.

| 개별 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 4 | 0 |
| 일반 앱 | 3 | 1 |
| 공식 래퍼 | 2 | 1 |
| 합계 | 9 | 2 |

- R10 기존 생성 및 신규 읽기 동의 불일치의 dispatch 전 거절과 typed port 대조 3건이 통과했다.
- G091 typed UTF-16 대상 및 한글 WM_CHAR HWND가 통과했다. N015 v13과 A038 역삭제 동의·재실행도 통과했다. A038 부모 및 격리 자식이 각각 통과했다. v13 부모는 writer 게시 후 의도적 종료와 재시작 probe 성공을 확인했다.
- N011 HWP canonical과 HWPX raw 열 개 머리 보존은 통과했다. HWPX canonical은 `paragraph_alignment.rs:2877`의 기존 문단 모양 매핑 단언에서 exit 101. 원시 SHA-256 `ECDC15D385E60AA3A08E1BE459D17AA622782CCFC83B6B855FD9AD0D662E6175`.
- N029 `current_history_summary_can_jump_past_a_saved_only_paragraph`는 `window_history_summary.rs:737`의 이름 붙인 이력 요약에서 대표 본문 굵기 문구가 기대값과 일치하지 않아 exit 101. 원시 SHA-256 `09B575A132523129747F0F138AFEF5BD2E81E11362C0F1CEC2A9B32C053C484B`.

원시 `build/nr26/batch73`. FQN, 명령, 실제 실행 수, 종료, 로그 지문의 `results.json` SHA-256 `9B11D5CE910A614CE30EDD180B741DF2BA0E6E465BA761595AD891C574C88F23`. 격리 EXE `33264DB31E63E83C2054ADE40FAC6B4BC44E3F5EF1EE7D14C2E5D1E3B57940E1`. 격리 타입 `FACE742A571E1A6433A11DF31171D416A3F36A4E750ECB7EEB53C7A1DEB0C38E`, 일반 타입 `4CACC9BCAF4D3BA13B04B5F103B62F9F7F93768A5B8BE51E78BFD64783BCA8EF`. 시료 26개와 보존 목록 3,399개의 전후 지문이 동일했다. 합성 자료와 로컬 루프백만 사용했다.
