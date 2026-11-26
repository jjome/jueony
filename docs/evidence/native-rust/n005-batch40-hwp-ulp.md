# N005 40차 HWP 5×5 HWND 높이 대조

기준 `06ddd0694`. 40차 `native_openai_n005_hwp_5x5.stderr.log`에서 첫 표의 저장·재열기 높이는 `230.42666666666665`와 `230.42666666666668` DIP였다. 두 값은 1 ULP 차이며 75를 곱해 HWPUNIT으로 반올림하면 둘 다 17282다. 로그 SHA-256은 `bc95d9fe8c4775deb9016474a39833b107992a6714453381984adbca912f2c5`이다.

시험에서 HWP 5×5의 첫 표 높이에만 같은 HWPUNIT과 최대 1 ULP를 함께 요구한다. 모든 표의 x·y·폭, 이웃 표 높이 및 다른 치수의 대조는 정확 비교를 유지한다. 제품의 정수 기하와 원시 저장 검사는 변경하지 않았다.

비교 함수와 단위 시험을 해당 소스에서 추출해 Windows GNU Rust 1.93.1 `rustc --test`로 소형 실행기만 링크했다. `build/n005-batch40-ulp/check.exe --exact hwp_subdivision_height_comparison_rejects_visible_changes --test-threads=1` 종료 코드 0. 실제 로그의 값은 통과했고 1 HWPUNIT 차이·2 ULP 차이·비유한 값은 거절했다. `exact.log` SHA-256 `27208c0c80264cbf1f3abf1b015822c65a0e304b6c194771acdbb52a77c8c194`. 전체 앱 링크와 HWND 재실행은 보류했다.
