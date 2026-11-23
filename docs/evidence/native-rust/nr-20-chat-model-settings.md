# NR-20 채팅별 모델 설정과 승인

2026-11-24 · G078, G079, R09의 업무 격리 합성 검증

`ChatModelSettings`는 버전, 기존 업무·채팅 ID, 제공자 ID, 모델 ID를 저장한다. `load`는 설정 안에 들어 있는 업무·채팅 ID를 현재 선택에서 얻은 ID와 대조하고, 제공자별 모델 규칙을 다시 적용한다. 승인 화면과 전송 경로는 복원한 `ModelSelection`으로부터 공식 주소를 계산한다. 저장 형식은 서버 주소와 키 필드를 거부한다.

## Window 연결 계약

1. 활성 업무와 채팅의 ID로 해당 채팅의 설정을 읽는다. 기존 채팅에 설정이 없으면 명시적으로 모델을 선택할 수 있게 한다. 손상, 버전 불일치, 참조한 채팅 불일치는 각각 해당 오류를 표시한다. 설정은 업무 저장소 소유자가 기존 갱신·삭제 정책에 따라 저장한다.
2. 복원한 제공자, 정확한 모델과 `selection().destination()` 및 실제로 보낼 입력을 표시한다. 사용자가 승인한 시점에 `ChatModelApproval::from_user_approval`을 호출한다.
3. 요청을 시작하기 직전에 활성 업무·채팅과 현재 설정을 다시 읽어 `into_network_consent`에 넘긴다. 업무, 채팅, 제공자나 모델이 승인 시점과 다르면 새로 승인받는다. 성공 시 같은 설정 스냅샷에서 선택한 제공자의 DPAPI 슬롯으로만 키를 읽고 동일한 선택과 승인으로 작업자를 시작한다. 프롬프트나 참고 자료 변경은 기존 입력 승인 흐름에서 다시 확인한다.
4. 설정 오류는 `ChatModelSettingsError`만 로그에 남긴다. 원본 설정 바이트, 자격증명과 요청 헤더는 로그 기록에서 제외한다. 실패 후 다른 채팅이나 제공자의 설정·키를 대신 사용하면 안 된다.

이 점검은 업무·채팅 격리를 선택했다. 공용 Window 및 업무 저장소 연결, 계정별 권한, 기관별 서버, 실제 호출은 후속 통합 범위다. 승인 변환은 작업 시작 시점의 스냅샷을 검증하므로 실행 중 탭 전환에 대한 취소 정책은 Window에서 결정한다.

## 합성 검증 재현

고정 엔진과 Windows GNU Rust 도구가 준비된 작업 트리에서 실행한다. 새 테스트는 소켓을 열지 않는다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr20-target --target x86_64-pc-windows-gnu --lib model_runtime::chat_model_settings
```

- 네 제공자를 각각 저장하고 재로딩한 뒤 정확한 모델과 공식 목적지가 유지되는지 검사한다.
- 업무 또는 채팅 ID가 다른 복사본, 승인 뒤 제공자 또는 모델을 바꾼 설정을 거부한다. 변경 없는 설정에서 발행한 승인은 기존 요청 검증을 통과한다.
- 잘린 JSON, 크기 초과, 미지원 버전, 알 수 없는 제공자, 주소 형태의 모델, 추가 서버·키 필드를 검사한다. 합성 문자열 `synthetic-secret-marker`를 넣은 손상 설정의 오류와 `ApiKey`의 Debug 표현에 해당 문자열이 노출되지 않는지 테스트가 단언한다. 실제 키나 사용자 프로필은 필요하지 않다.

검증된 기존 Cargo 의존성과 Windows GNU `rustc --test`로 현재 소스를 컴파일했다. `nr20-chat-settings-test.exe model_runtime`에서 신규 3개를 포함해 28개 통과, 0개 실패, 루프백 전용 13개 제외였다. 로그는 `build/rhwp-wrap/nr20-chat-settings-test.log`에 있으며 SHA-256은 `2cc2fe6916a116565c1fc68c11486ea7250a40b91534bac0e4676f3b318bd5ef`이다.
