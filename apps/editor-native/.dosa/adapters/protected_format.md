# 암호 보호 문서의 형식 바이트 어댑터

이 문서는 `apps/editor-native/src/adapters/protected_format.rs`와 대응한다. 암호가 걸린 HWP·HWPX 바이트의 인증, 쪽 투영, 재인코딩을 `rhwp-wrap` 공개 계약에 요청하고 결과를 Jueony 값으로 돌려준다. [래퍼 공개 계약](../../../../engine/rhwp-wrap/.dosa/lib.md) · [Windows 파일 저장 어댑터](file_storage.md)

## 자기 계약과 사용 계약

모든 호출은 넘겨받은 바이트만 메모리에서 다룬다. 파일을 열거나 식별하거나 쓰지 않는다. 파일 바인딩, 검증된 게시와 게시 뒤 읽기 확인, 복구 수명은 파일 저장 어댑터가 맡는다. 래퍼의 값과 오류는 이 경계에서 끝나고 호출자는 `DocumentError`와 Jueony 모델 값만 받는다.

| 호출 | 결과 | 실패 |
| --- | --- | --- |
| `is_password_protected` | 암호가 필요한 네이티브 문서인지 | 없음 |
| `verify_password` | 인증 성공 | 틀린 암호와 읽을 수 없는 보호 입력은 같은 `ProtectedDocument` |
| `change_password` | 새 암호의 암호문 바이트 | `InvalidNewPassword`, 인증 실패 `ProtectedDocument`, `ContentLoss`, 재열기 확인 실패 `EngineFailure` |
| `unprotected_copy` | 메모리에서 재열기를 확인한 같은 형식 평문 바이트 | `ProtectedDocument`, `ContentLoss`, `EngineFailure` |
| `page_count` · `page` | 쪽 수, 한 쪽의 크기와 글자 조각 | 인증 실패 `ProtectedDocument`, 범위 밖 쪽은 `None` |
| `ProtectedBody` | 인증된 본문의 유일 범위 조회, 확인된 문구 교체, 암호문 재인코딩 | 범위·문구 불일치 `InvalidRange`, `ContentLoss`, `EngineFailure` |
| `encode_protected_copy` | 열린 문서의 별도 암호 사본 바이트 | `ContentLoss`, `EngineFailure` |

## 로컬 IPR

1. 요청 형식을 래퍼 형식으로 바꾸고 바이트와 암호를 그대로 넘긴다.
2. 성공 값은 Jueony 모델로 옮긴다. 쪽 글자 조각의 문자열은 복사하지 않고 이동해 평문 사본을 늘리지 않는다.
3. 실패는 호출자가 처리할 수 있는 인증·손실·실행 오류로 구분해 돌려준다. 어떤 실패에서도 게시할 바이트는 만들어지지 않는다.
