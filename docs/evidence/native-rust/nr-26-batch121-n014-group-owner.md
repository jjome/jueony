# NR-26 121차 N014 그룹 글상자의 렌더 소유

정규 엔진 259 `41f7050456583572`의 별도 사본에 엔진 SHA-256 `e2ee2e1cbc1075c42abd68e615eafa367481482fd011638e6c8a925b2378b24c`, 래퍼 시험 SHA-256 `2c46211b264919ecf8e268a1852b5da48e779ee6ed5904cce08cab7046473cfc`를 적용했다. 정규 준비본과 두 합성 형식의 원본을 보존했다.

`rhwp::objects::tests::n014_group_leaf_text_cannot_alias_direct_rectangle_hwp`와 `n014_group_leaf_text_cannot_alias_direct_rectangle_hwpx`가 각각 1건 실행돼 종료 0이었다. 최상위 본문 그룹의 직속 비회전 Rectangle에서 부모 본문 주소와 그룹 자식 인덱스 표식을 확인했다. 다시 연 문서의 실제 쪽에서 원래 그룹의 모델 글상자와 렌더 하위 텍스트를 연결했다. 같은 문구를 가진 직속 본문 글상자와 글상자가 없는 다른 자식은 그 소유 증명을 통과하지 않았다. 기존 [Win32 선택 거절 대조](nr-26-batch118-application.md#n014-그룹-글상자-보기-거절)와 분리한 진단이다.

PNG나 중첩 그룹, 회전·반전, 실제 자식 재정렬과 개별 런의 좌표·클립·겹침은 이 실험의 검증 범위 밖이다. 제품 보기 저장·선택 복원은 계속 기존 가드를 사용한다.

봉인 EXE SHA-256 `02e89c24b6840eb6ae8a3695d286ecb662ccfc843cd0417b5ee3b343a6023823`. `build/nr26/preserved-batch121-n014`의 `results.json` SHA-256 `d782111550c25d3c5395e060c1fad102f4e2cc9d7236d28160a4b85bcb392ec8`. 같은 폴더의 121차 최종 영수증 SHA-256 `3d15199a9d318fa42d01dddcebca93eaadd095432089160325aa7c6abfdf6ac4`. 121차는 래퍼 6건을 실행해 4건을 통과했고, G132의 두 플래그는 별도로 실행했다. [A021 방출 진단](nr-26-batch121-a021-emission.md) · [G132 후속 문단 진단](nr-26-batch121-g132-successor.md)

## 127차 그룹 문구 클릭의 직속 편집 차단

정규 260 `ed7cf5317d29dd09`의 격리 Win32 앱에서 합성 HWP·HWPX의 그룹 문구를 실제 창으로 클릭했다. 직속 글상자 선택과 F2 캐럿 편집이 진입하지 않았으며 TSF 글상자 쓰기 상태가 열리지 않았다. 문서 리비전과 미저장 상태, 원본 파일 바이트가 유지됐다.

`window::window_tabs_test::n014_group_text_hit_keeps_direct_rectangle_edit_closed_in_both_formats`는 부모·자식 각각 실제 1건, 종료 0이었다. 시험 후보 `1fd1ab4cb91e97bc9164e7d73d9e43d74702d396`에서 앱 시험 파일을 대조했다. 봉인 EXE SHA-256 `baa1f5ed26201bd211cd9cd82813c0f0cf9738491ee1ceb9c1c88626a94600c1`, `actual/results.json` SHA-256 `91514ef4637f3494f7c1bc0048ceea13ce7e6840a04bfadf9c55792b57e95907`, 최종 영수증 SHA-256 `e9466b1e4822e11045db1db33be404ed2451f4f955b3e093449cb8e9bf645310`. 원시는 격리 `build/nr26/batch127-app-retry/app`이다.

이번 앱 검증은 기존 직속 글상자 편집과 TSF 경계를 다룬다. 그룹 자식의 읽기 전용 선택과 실제 자식 순서에 대한 양성은 후속 범위다.

## 130차 저장된 그룹 자식 순서와 가시 범위

정규 260 `ed7cf5317d29dd09`의 폐기 사본에 121차 엔진·래퍼 소유 패치와 저장 자식 순서 시험을 적용했다. 세 패치의 원시 SHA-256은 순서대로 `e2ee2e1cbc1075c42abd68e615eafa367481482fd011638e6c8a925b2378b24c`, `2c46211b264919ecf8e268a1852b5da48e779ee6ed5904cce08cab7046473cfc`, `f91ed3ac8b34d2489136f674ac5cb9f27aadee42fc16d0a72e8451d5a3100122`다.

| 래퍼 표적 | 확인 결과 |
| --- | --- |
| `n014_group_run_ranges_follow_saved_child_order_hwp` | 저장·재열기 뒤 표지가 실제 두 자식 순서를 따랐다. 같은 문구의 직속 사각형과 그룹 자식 소유를 구분했다. |
| `n014_group_run_ranges_follow_saved_child_order_hwpx` | 별도 HWPX에서 동일한 소유와 순서 조건을 검증했다. |

두 형식에서 가시 런의 UTF-16 범위와 페이지·문서·사각형 클립, 런 사이 및 독립 사각형과의 비겹침을 확인했다. 각각 실제 1건, 종료 0이었다. 앱에서 그룹 자식을 읽기 전용으로 선택하는 양성 경로는 이어서 구현한다.

봉인 EXE SHA-256 `2f6b5dc77e6327ded8c7ec0386d81aa33dd045a4a5da749e2ad94c139260ba54`, `actual/results.json` SHA-256 `6e031b5c437b1e5cbb3eaafa834be06b824eaa65f01dd093be626300be05514b`. 원시 `build/nr26/batch130-runtime/n014`.

## 134차 공개 읽기 전용 조회의 양성 거절

정규 261과 기존 소유 표식·저장 순서 검증의 폐기 사본에서 공개 그룹 텍스트 조회를 추가했다. 수평 글상자의 단일 셀 문맥, 그룹 자식 표식, 모델 원문과 런의 문자 일치, UTF-16 범위와 전체 클립을 확인하는 후보를 사용했다. 빌드는 통과했다.

HWP·HWPX의 두 저장 순서 표적은 각각 실제 1건을 실행했다. 두 형식 모두 기존 모델·렌더 소유 및 가시 런 확인을 지난 뒤 첫 공개 조회에서 값이 없어 종료 101이었다. 어느 조건이 첫 거절인지 식별하는 별도 관측이 필요하다. 실제 창 양성 시험과 제품 반영은 래퍼 조회가 통과한 뒤 진행한다.

봉인 EXE SHA-256 `da73a3389d55037888e494c81ddcdb2f4fe2bdc1f7d1c145832d97c80b173193`, `results.json` SHA-256 `92cd6a92817d526a0dc471af87390f2c8607eca8369a33dc3b3fc49f6e67b595`. 원시 `build/nr26/preserved-batch134-n014`.

### 최초 거절의 렌더 경로

같은 B134 엔진 RLIB으로 조회 실패 시 최초 조건만 기록하는 시험을 링크했다. 양형식이 1건씩 실행돼 둘 다 `group_slot`에서 거절됐다. 실제 경로는 `Page → Group → Rectangle → TextBox → TextLine → TextRun`이었고, 이전 조회는 `Page → Body → Column → Group`으로 한정했다. 두 형식 모두 클릭 지점에 런 하나가 있었고 그룹 자식 표식 `(0, 0, 3, 0)`, 원문 시작 0, 본문 문단과 컨트롤의 수평 글상자 문맥을 기록했다. 원문과 렌더 런은 일치했으며 6개 scalar, 7개 UTF-16 단위였다.

시험은 제품 가드를 유지해 두 표적 모두 종료 101이었다. 다음 확인은 실제 쪽에 직접 그린 최상위 그룹을 그 표식·원문·경계로 검증하는 좁은 경로다. 진단 EXE SHA-256 `66383572f33cd1d104cce93b317f89cf545809050515726cfe823843931dcbdc`. HWP·HWPX의 각 stderr SHA-256은 `e4b76f1ef10d0f9318a6d98c5a84ce270a8d3164ff913415ad1cc9890a839d08`, `0d133ed351f702606c87367cc95da41f10d4f654fd9254a7017bb503ad7a1a06`. 원시 `build/nr26/preserved-batch134-n014/first-guard`.

### 페이지 직속 그룹의 보정된 공개 조회

같은 봉인 엔진에서 최상위 본문에 있고 글자처럼 배치되지 않은 그룹의 실제 페이지 직속 경로를 확인했다. 두 형식은 저장 자식 순서 두 가지에서 소유자 표식, 사각형 자식, 원문 일치와 페이지·사각형 클립을 모두 다시 대조했다. 단·본문 아래 기존 경로는 상속 클립을 유지하며 중첩 그룹, 다른 소유자와 겹친 히트 조건은 거절한다.

HWP·HWPX 지정 표적은 각각 1건 실행, 종료 0이었다. 보정 EXE의 SHA-256은 `7d287e4b666f4eb615872a6f29442707f15bcf27b4c570c56bce05603a30b09c`다. 별도 후보에서 두 순서의 양형식 시료 네 개를 생성했고, 지문과 두 exact를 `fixture-receipt.json`에 봉인했다. 영수증 SHA-256 `2dd702d7557c00acf5cae8264efee83e2b596a72792a49898298fa2e900bc7d7`. 원시 `build/nr26/preserved-batch134-n014/float-proof`. 실제 Win32 읽기 전용 강조와 탐색·보호는 후속이다.
