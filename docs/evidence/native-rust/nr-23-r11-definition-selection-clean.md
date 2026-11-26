# NR-23/R11 정의 선택 신원 통합 후보

기준은 `30dc1a14b`이며, 실험 파일을 포함하지 않고 `041a19d36`의 제품 경계 및 필요한 회귀만 옮겼다. 기존 후보와 그 원시 실행 로그는 이전 브랜치와 작업트리에 남아 있다.

Windows 파일 ID와 정확한 v1 바이트 지문은 정의 선택에서만 캡처한다. 저장 잠금 아래 현재 정의의 신원을 대조하고, 게시 직전에 대상 신원을 다시 확인한다. 정의가 아닌 일반 기록과 두 줄 기록은 기존 바이트 재검증과 파일 교체 경로를 계속 사용한다. 공용 게시 함수의 기본 콜백은 파일 ID를 읽지 않으며 두 줄 저장 모듈은 기준과 바이트가 같다. 제품 저장 스키마와 공개 v1은 그대로다.

기존 `r11_macro_rename` 통합 표적에 `r11_identical_v1_recreation_rejects_the_old_definition_selection`을 추가했다. 정의를 삭제한 뒤 동일한 v1 바이트로 다시 작성한 경우 이름 변경·삭제·검토된 세 기록 게시에서 이전 선택을 거절하는지 검사한다. 최신 선택, 이전 독립 레시피의 바이트와 공개 v1 읽기를 대조한다. 별칭 및 실험 테스트에 의존하지 않는다.

`git diff --check`와 소스 검사는 통과했다. 소스 로그는 `build/r11-cell-publication/selection-clean-source.log`다. #17 링크와 겹치지 않도록 현 기준에서 새 Rust 컴파일·표적 실행은 시작하지 않았다. 선행 후보의 런타임 결과는 최종 후보 결과로 합산하지 않는다. 정규 경량 필터는 `--test r11_macro_rename -- --exact r11_identical_v1_recreation_rejects_the_old_definition_selection --nocapture`다.
