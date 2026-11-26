# NR-02 R01 공개 문서 계약과 편집 정책 개정

기준 `cb53826188bd14ac020b1745167634f6f68eedb8`, 후보 `a8457e899934ec207f220aef1ca84ef048d47bdc`. 네이티브 핵심 계약의 문서/개정·좌표·파일 결과 타입은 Agent·매크로·provider 구현을 가져오지 않는다. 편집기와 파일 협력 기능은 별도 호출을 갖는다. R04의 래퍼 타입 이관과 전체 R01의 9개 모듈·canonical schema는 이 근거의 완료 범위가 아니다.

[공개 저장 소비자](r01-native-save-ownership-afa8b501.md)와 [22차](nr-26-batch22-windows-plan.md)는 다른 편집기의 같은 개정과 이전 개정 저장 거절, 양형식 성공 영수증·재열기를 실행했다. [25차](nr-26-batch25-windows-plan.md)는 재열기·복원 뒤 이전 승인 거절을 통과했고, [26차](nr-26-batch26-windows-plan.md)는 공개 비교에서 다른 편집기와 닫힌 문서 거절을 확인했다. 기존 `native_file_flow`의 동일 바이트 교체 회귀는 파일 동일성을 검사하고 새 경로 저장 후 재열기를 검증한다. 코드 계약에서 문서 ID는 프로세스 안의 살아 있는 문서 수명에만 사용하고, 좌표는 UTF-8 바이트·쪽 DIP·물리 HWPUNIT을 구분하며, 저장 영수증은 버전·형식·경로를 식별한다.

누락된 한 곳은 `bind_workspace_edit_policy`의 현재 개정 검사였다. 기존 공개 호출은 유지하고, Host가 살아 있는 정확한 개정에서만 연결을 바꾸게 했다. 기존 양형식 외부 표적 `workspace_body_edit_undo_and_approved_macro_in_both_formats`에 이전 개정의 재지정이 현재 문서의 작업 폴더 잠금을 바꾸지 못하는 단언을 추가했다.

Windows GNU Rust 1.93.1에서 35차 `83396f2f`의 공식 257 의존 산출물을 읽기만 했다. 엔진 래퍼와 잠금 파일·manifest·이력 어댑터가 일치했다. 새 앱 라이브러리와 외부 시험의 `--emit=metadata` 모두 종료 0이다. 원시 로그는 `build/rhwp-wrap/validation-a8457e899-r01`에 있다. 새 EXE 링크와 변경 단언의 런타임 실행은 36차 이후 별도 순번이다.
