# NR-26 121차 N014 그룹 글상자의 렌더 소유

정규 엔진 259 `41f7050456583572`의 별도 사본에 엔진 SHA-256 `e2ee2e1cbc1075c42abd68e615eafa367481482fd011638e6c8a925b2378b24c`, 래퍼 시험 SHA-256 `2c46211b264919ecf8e268a1852b5da48e779ee6ed5904cce08cab7046473cfc`를 적용했다. 정규 준비본과 두 합성 형식의 원본을 보존했다.

`rhwp::objects::tests::n014_group_leaf_text_cannot_alias_direct_rectangle_hwp`와 `n014_group_leaf_text_cannot_alias_direct_rectangle_hwpx`가 각각 1건 실행돼 종료 0이었다. 최상위 본문 그룹의 직속 비회전 Rectangle에서 부모 본문 주소와 그룹 자식 인덱스 표식을 확인했다. 다시 연 문서의 실제 쪽에서 원래 그룹의 모델 글상자와 렌더 하위 텍스트를 연결했다. 같은 문구를 가진 직속 본문 글상자와 글상자가 없는 다른 자식은 그 소유 증명을 통과하지 않았다. 기존 [Win32 선택 거절 대조](nr-26-batch118-application.md#n014-그룹-글상자-보기-거절)와 분리한 진단이다.

PNG나 중첩 그룹, 회전·반전, 실제 자식 재정렬과 개별 런의 좌표·클립·겹침은 이 실험의 검증 범위 밖이다. 제품 보기 저장·선택 복원은 계속 기존 가드를 사용한다.

봉인 EXE SHA-256 `02e89c24b6840eb6ae8a3695d286ecb662ccfc843cd0417b5ee3b343a6023823`. `build/nr26/preserved-batch121-n014`의 `results.json` SHA-256 `d782111550c25d3c5395e060c1fad102f4e2cc9d7236d28160a4b85bcb392ec8`. 같은 폴더의 121차 최종 영수증 SHA-256 `3d15199a9d318fa42d01dddcebca93eaadd095432089160325aa7c6abfdf6ac4`. 121차는 래퍼 6건을 실행해 4건을 통과했고, G132의 두 플래그는 별도로 실행했다. [A021 방출 진단](nr-26-batch121-a021-emission.md) · [G132 후속 문단 진단](nr-26-batch121-g132-successor.md)

## 127차 그룹 문구 클릭의 직속 편집 차단

정규 260 `ed7cf5317d29dd09`의 격리 Win32 앱에서 합성 HWP·HWPX의 그룹 문구를 실제 창으로 클릭했다. 직속 글상자 선택과 F2 캐럿 편집이 진입하지 않았으며 TSF 글상자 쓰기 상태가 열리지 않았다. 문서 리비전과 미저장 상태, 원본 파일 바이트가 유지됐다.

`window::window_tabs_test::n014_group_text_hit_keeps_direct_rectangle_edit_closed_in_both_formats`는 부모·자식 각각 실제 1건, 종료 0이었다. 시험 후보 `1fd1ab4cb91e97bc9164e7d73d9e43d74702d396`에서 앱 시험 파일을 대조했다. 봉인 EXE SHA-256 `baa1f5ed26201bd211cd9cd82813c0f0cf9738491ee1ceb9c1c88626a94600c1`, `actual/results.json` SHA-256 `91514ef4637f3494f7c1bc0048ceea13ce7e6840a04bfadf9c55792b57e95907`, 최종 영수증 SHA-256 `e9466b1e4822e11045db1db33be404ed2451f4f955b3e093449cb8e9bf645310`. 원시는 격리 `build/nr26/batch127-app-retry/app`이다.

이번 앱 검증은 기존 직속 글상자 편집과 TSF 경계를 다룬다. 그룹 자식의 읽기 전용 선택과 실제 자식 순서에 대한 양성은 후속 범위다.
