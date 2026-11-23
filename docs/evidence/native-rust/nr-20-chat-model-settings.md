# NR-20 채팅별 모델 설정과 승인

2026-11-24 · G078, G079, R09의 업무 격리 합성 검증

`ChatModelSettings`는 버전, 기존 업무·채팅 ID, 제공자 ID, 모델 ID를 저장한다. `load`는 설정 안에 들어 있는 업무·채팅 ID를 현재 선택에서 얻은 ID와 대조하고, 제공자별 모델 규칙을 다시 적용한다. 승인 화면과 전송 경로는 복원한 `ModelSelection`으로부터 공식 주소를 계산한다. 저장 형식은 서버 주소와 키 필드를 거부한다.

## Window 연결 계약

1. `WorkspaceStore::refresh`로 현재 스냅샷을 읽고 활성 업무와 채팅의 `ChatThread::model_settings()`를 확인한다. 설정이 없으면 명시적으로 모델을 선택하게 한다. 모델 선택 또는 해제는 화면에 표시된 스냅샷 리비전과 함께 `WorkspaceStore::set_chat_model`을 호출한다. 저장에 성공하면 새 리비전의 설정을 화면에 표시한다. 저장 오류는 현재 선택을 갱신하기 전에 표시한다.
2. 복원한 제공자, 정확한 모델과 `selection().destination()` 및 실제로 보낼 입력을 표시한다. 사용자가 승인한 시점에 `ChatModelApproval::from_user_approval`을 호출한다.
3. 요청을 시작하기 직전에 승인 화면에 사용한 업무 스냅샷 리비전과 승인 객체를 `WorkspaceStore::confirm_chat_model`에 넘긴다. 이 포트는 디스크를 새로 읽고 리비전, 활성 업무·채팅과 현재 제공자·모델을 검증한다. 변경이나 설정 없음으로 재평가가 실패하면 화면을 다시 읽고, 새 설정을 표시한 후 재승인한다. 성공 시 반환받은 선택의 제공자 DPAPI 슬롯에서 키를 읽고 같은 선택과 승인으로 작업자를 시작한다. 프롬프트나 참고 자료 변경은 기존 입력 승인 흐름에서 다시 확인한다.
4. 설정 오류는 `ChatModelSettingsError`만 로그에 남긴다. 원본 설정 바이트, 자격증명과 요청 헤더는 로그 기록에서 제외한다. 실패 후 다른 채팅이나 제공자의 설정·키를 대신 사용하면 안 된다.

설정 수명은 채팅과 같다. 이전 스키마 1 스냅샷에 선택 필드가 없으면 선택 없음으로 읽으며, 선택 해제 시 해당 필드를 생략한다. 손상된 모델 설정이나 다른 채팅에 복사된 설정은 기존 손상 스냅샷 경로로 거부하고 원본 파일을 보존한다. 정상 저장은 기존 잠금, 리비전 검사 및 원자적 게시를 사용한다.

공용 Window 연결, 계정별 권한, 기관별 서버 및 실제 호출은 후속 통합 범위다. 포트는 작업 시작 시점의 스냅샷을 검증하므로 실행 중 탭 전환에 대한 취소 정책은 Window에서 결정한다.

## 합성 검증 재현

고정 엔진과 Windows GNU Rust 도구가 준비된 작업 트리에서 실행한다. 새 테스트는 소켓을 열지 않는다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr20-target --target x86_64-pc-windows-gnu --lib model_runtime::chat_model_settings
```

- 네 제공자를 각각 저장하고 재로딩한 뒤 정확한 모델과 공식 목적지가 유지되는지 검사한다.
- 업무 또는 채팅 ID가 다른 복사본, 승인 뒤 제공자 또는 모델을 바꾼 설정을 거부한다. 변경 없는 설정에서 발행한 승인은 기존 요청 검증을 통과한다.
- 잘린 JSON, 크기 초과, 미지원 버전, 알 수 없는 제공자, 주소 형태의 모델, 추가 서버·키 필드를 검사한다. 합성 문자열 `synthetic-secret-marker`를 넣은 손상 설정의 오류와 `ApiKey`의 Debug 표현에 해당 문자열이 노출되지 않는지 테스트가 단언한다. 실제 키나 사용자 프로필은 필요하지 않다.

검증된 기존 Cargo 의존성과 Windows GNU `rustc --test`로 현재 소스를 컴파일했다. `nr20-chat-settings-test.exe model_runtime`에서 신규 3개를 포함해 28개 통과, 0개 실패, 루프백 전용 13개 제외였다. 로그는 `build/rhwp-wrap/nr20-chat-settings-test.log`에 있으며 SHA-256은 `2cc2fe6916a116565c1fc68c11486ea7250a40b91534bac0e4676f3b318bd5ef`이다.

## 업무 저장소 포트 검증

같은 방식으로 현재 라이브러리 소스를 다시 컴파일하고 `nr20-chat-store-test.exe workspaces::store`(13개 통과)와 `nr20-chat-store-test.exe model_runtime`(27개 통과)를 실행했다. 로그는 각각 `build/rhwp-wrap/nr20-chat-store-test.log`, `build/rhwp-wrap/nr20-chat-runtime-test.log`에 있다. 재현용 위 Cargo 명령의 마지막 필터를 각각 `workspaces::store`, `model_runtime`으로 바꾸어 실행할 수 있다.

신규 저장소 검사에서는 이전 스냅샷, 저장·재시작·해제, 동일 값 재저장, 교차 업무 쓰기 거부 및 손상 파일 보존을 확인했다. 다른 창이 같은 이름의 모델을 다른 제공자로 바꾸면 기존 승인과 리비전으로 시작할 수 없다. 현재 리비전을 사용하더라도 이전 제공자의 승인이나 같은 모델을 선택한 다른 채팅의 승인은 거부된다. 외부 호출이나 실제 키 조회 없이 실행했다.
