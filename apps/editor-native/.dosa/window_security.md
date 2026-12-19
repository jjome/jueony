# 문서 보안 창 명령

이 문서는 `apps/editor-native/src/window_security.rs`, `host_security.rs`, `sealed_text.rs`, `security_level.rs`, `security_password_dialog.rs`, `window_privacy_protection.rs`와 대응한다.

- **문서 암호:** 문서 암호 설정(`ProtectOriginal = 1854`)과 변경/해제(`ChangeDocumentPassword = 11600`)는 열린 문서에 바로 걸고 다음 저장에 적용한다. 열기 암호는 `Host`의 메모리에만 있고 문서를 닫으면 지워진다. 로그·설정·되돌리기 기록·복구본에는 쓰지 않는다.
- **자동 복구본:** 열기 암호가 있으면 복구본도 그 암호로 암호화하고, 열 때 암호를 묻는다. 암호를 걸 때 이 문서의 평문 복구본만 지운다. 다른 문서나 출처를 모르는 복구본은 그대로 두며 암호 걸기를 막지 않는다.
- **쓰기 암호:** 한글의 저장 위치가 공개되지 않아 Jueony 기록을 쓴다. HWP는 루트 스트림 `JueonyWriteProtection`, HWPX는 `Scripts/JueonyWriteProtection.txt`에 `JueonyWrite:1:<반복>:<소금>:<PBKDF2-HMAC-SHA256>`을 둔다. 맞는 암호가 없으면 읽기 전용으로 봉인한다. 한글은 이 기록을 확인하지 않는다.
- **배포용 문서:** HWP만 만든다. `ViewText`를 AES-128 ECB로 암호화하고 암호의 SHA-1과 제한을 첫 레코드에 둔다(엔진 `serializer/distribution.rs`). 열면 읽기 전용이고 복사·인쇄 제한은 `Host`와 클립보드에서 막는다. 일반 `open_document`는 배포용 문서를 계속 거절하므로 끼워 넣기 같은 기능이 내용을 꺼내지 못한다.
- **개인 정보 보호:** 가린 글은 `%cpr`(PRIVATE_INFO) 필드이고, 명령은 `JueonyPrivate:1:<반복>:<소금>:<논스>:<AES-256-GCM 암호문과 표>`이다. 한글이 만든 보호 필드의 암호 방식은 알 수 없어 풀지 않는다.
- **보안 수준:** `security_levels.txt`에 문서와 매크로 수준을 둔다. 읽을 수 없으면 보통이다. 실행 파일 링크는 어느 수준에서도 열지 않는다.
- **매크로:** 스크립트는 `macro_script.rs`의 해석기만 실행한다. 먼저 끝까지 계산해 할 일 목록을 만들고, `window_macro_run.rs`가 하나씩 보낸다.
