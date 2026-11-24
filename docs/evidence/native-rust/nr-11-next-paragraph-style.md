# NR-11 G037 · A008 다음 문단 스타일

기준은 `0f7f45b5`다. 엔진에 이미 저장된 문단 스타일의 다음 ID를 사용한다. 일반 본문의 문단 끝에서 나누면 새 문단에 유효한 다음 스타일의 문단·글자 모양을 적용한다. 중간 분할은 기존 스타일과 이어지는 글자 모양을 유지한다. 자기 연결, 없는 다음 ID, 글자 스타일을 가리키는 링크는 기존 분할을 사용한다. 순환 연결은 Enter마다 한 링크씩 이동한다.

분할과 다음 스타일 적용은 기존 편집 이력 한 건으로 실행한다. 문자 모양이나 문단 모양이 계획과 다르면 엔진 체크포인트가 복원된다. 기존 붙여넣기와 강제 쪽 나누기는 각각의 포트를 계속 사용한다.

고정 Windows GNU 환경에서 `cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib paragraph_alignment -- --nocapture`를 실행했다. **12건 통과**. 양형식에서 이모지 뒤 중간 분할과 문단 끝 분할, 문단·글자 모양과 옆 본문 유지, 순환, 자기 연결, 없는 ID와 글자 정의 대상, 체크포인트 복원을 확인했다. 로그는 `build/rhwp-wrap/next-style-wrapper.log`다.

## A008 편집기 포트

`Jueony::next_paragraph_style(version, style_id)`는 유효한 다음 문단 스타일 ID를 조회한다. 없는 다음 정의를 가리키면 `None`을 반환한다. `set_next_paragraph_style(version, style_id, next_id)`는 기존 문단 정의의 연결 하나를 수정하며 같은 값은 이력을 추가하지 않는다. 자기 연결, 순환, 바탕글을 목적지로 설정하는 것이 가능하다. 바탕글 원본, 글자 정의, 잠금 양식, 비정규 HWP 레코드와 오래된 대상 버전은 거절한다. 새 메뉴와 Native Agent 도구 등록은 별도 범위다. 이번 검사에서 외부 모델과 실제 사용자 프로필은 사용하지 않았다.

## Win32 Enter와 저장 재열기

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_next_paragraph_style_enter_and_history_roundtrip body_style_menu_applies win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1
```

합성 문서에서 포트로 연속 스타일을 지정한 뒤 HWP와 HWPX로 저장했다. 실제 편집 창에 Enter 문자를 보내 끝·중간 분할과 새 문단 캐럿을 대조했다. 두 형식 각각의 적용, Undo, Redo를 저장·재열어 기존 문단의 스타일·가운데 정렬·이모지 밑줄, 옆 문단의 원문 및 입력 파일 바이트를 확인했다. 연결 편집의 Undo/Redo, 같은 값 재적용과 보호·잘못된 ID·오래된 버전 거절도 검증한다.

최종 Win32 **3건 통과**, 래퍼 재실행 **12건 통과**. 래퍼에서는 다음 정의의 글자 모양 참조가 깨진 경우도 기존 스타일로 분할되는 것을 확인했다. 실행 로그는 `build/rhwp-wrap/next-style-win32.log`와 `build/rhwp-wrap/next-style-wrapper.log`에 있다.
