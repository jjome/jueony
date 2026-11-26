# N005 41차 HWP 5×5 재열기 좌표 비교

기준 `08419a53a`. 41차 실제 HWND 로그에서 앞서 수정한 표 높이 단언을 통과한 뒤, 텍스트 경계의 y가 `350.72841829423083`와 `350.7284182942309` DIP라서 실패했다. 로그에 보고된 x·폭·높이와 글자 속성은 같았다. `batch41-g110-fixed/approved-hwnd/native_openai_n005_hwp_5x5.stderr.log` SHA-256은 `854fe615bda6e518f50d4186b49f9d00fb65f85c1e9772954d5c1bf0b2fa38ce`다.

HWP 5×5에서 첫 표 높이와 고유 문구의 세로 원점(경계 y·기준선 y)에만 동일 HWPUNIT 및 최대 1 ULP 조건을 사용한다. 같은 세로 원점 이외의 렌더 필드와 글꼴·서식은 정확 비교한다. 표 x·y·폭·이웃 높이도 그대로 정확 비교한다. 각 조각은 소유 표와 행·열로 찾고, 격자 공유 경계와 외곽은 기존 정수 대조를 사용한다. 서로 같은 편집 상태를 저장한 Undo 및 Redo의 전체 페이지 대조는 정확 비교를 유지한다. 제품 코드나 HWPX 및 기존 4×4 비교 조건에는 변경이 없다.

소스의 좁은 음성 단위 표적 `hwp_subdivision_coordinate_comparison_rejects_visible_changes`를 준비했다. 링크 없이 별도 PowerShell에서 같은 비트·HWPUNIT 연산으로 두 로그 값을 통과시키고 1 HWPUNIT 이동, 같은 HWPUNIT의 2 ULP 차이, 비유한 값을 거절했다. `git diff --check` 통과. `build/n005-batch41-ulp/coordinates.log` SHA-256은 `63005d98e03322cc72258768f37fb6b1a31aed41551ffdfd6453068ef28cfb7d`다. Rust 단위 표적과 실제 HWND 재실행은 미실행이다.
