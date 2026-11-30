# 평문 원본의 암호 원본 전환

이 문서는 `apps/editor-native/src/host_protected_conversion.rs`와 대응한다. 열린 평문 문서의 바인딩된 원본을 같은 경로의 암호 원본으로 저장하고, 그 원본의 평문 자동 복구본을 지운다. [자동 복구 저장소 범위 고정](adapters/recovery_scope.md) · [열린 문서의 저장 유스케이스](host_save.md) · [암호 보호 형식 어댑터](adapters/protected_format.md)

## 자기 계약과 사용 계약

`Jueony::convert_to_protected_original(version, 암호, 확인, &mut 고정)`은 성공하면 저장 영수증과 지운 평문 초안 수를 돌려주고 평문 문서를 닫는다. 호출자는 그 원본을 보호 문서로 다시 연다. 고정은 같은 원본의 식별(`Jueony::recovery_scope_key`)로 만든 것이어야 한다.

| 실패 | 남는 상태 |
| --- | --- |
| `InvalidConfirmation` | 아무것도 바뀌지 않는다 |
| `Scope(..)` | 다른 원본의 고정, 다른 저장소, 새 세대, 이미 진행 중이거나 끝난 전환, 막는 초안. 아무것도 쓰지 않았고 초안도 그대로다 |
| `File(..)` | 인코딩이나 디스크가 게시 전에 거절했다. 원본·문서·바인딩·초안이 그대로이고 전환 기록은 되돌린다 |
| `OutcomeUnknown` | 암호 원본이 게시됐을 수 있으나 읽기 확인에 실패했다. 초안과 전환 기록이 남고 작성기는 계속 막힌다. 재시작 때 디스크 원본으로 판정한다 |
| `Unsettled` | 암호 원본은 확인됐고 평문 문서는 닫혔지만 초안 정리나 기록 완료를 마치지 못했다. 재시작 때 마저 정리한다 |

## 로컬 IPR

1. 확인 암호, 읽기 전용 봉인, 고정 키와 바인딩 원본의 식별 일치를 확인한다.
2. `begin_conversion`으로 작성기를 멈추고 원본 경로를 기록한다.
3. `conversion_survey`가 막으면 전환을 되돌리고 끝낸다.
4. 암호 바이트를 `save_to_binding`으로 같은 경로에 검증 게시한다.
5. 평문 문서와 바인딩을 닫는다.
6. 고정 저장소의 이 원본 평문 초안을 지운 뒤 `finish_conversion`으로 기록을 끝낸다.

업무 Git 이력의 평문 버전은 지우지 않는다. 파일 메뉴의 "원본에 암호 걸기"가 이 유스케이스를 부른다. [원본에 암호 걸기 창 명령](window_protected_original.md)
