# NR-11 A029 일반 본문 글꼴 참조 적용

## 통합 계약

- `Jueony::body_font_ids_at(version, position)`은 해당 위치의 문서 내부 글꼴 참조 일곱 개를 반환한다. 순서는 한글, 영어, 한자, 일본어, 기타, 기호, 사용자다. 각 ID는 해당 언어의 글꼴 목록에서 0부터 시작한다.
- `Jueony::set_body_font_ids(version, range, ids)`는 일반 본문 한 문단의 UTF-8 바이트 범위에 일곱 참조를 적용한다. 대상 문서에 이미 선언된 글꼴을 사용한다. 빈 범위와 값이 같은 범위는 문서 버전과 이력을 유지한다.
- 호출자는 선택을 캡처한 문서 버전과 범위를 전달하고, 성공 후 반환 버전으로 갱신한다. 본문과 선택의 바이트 좌표가 유지되므로 UI는 기존 선택을 그대로 보관할 수 있다.
- 오래된 버전은 `StaleVersion`, UTF-8 경계를 벗어난 범위와 존재하지 않는 참조는 `InvalidRange`다. 원본 서식이나 보존 데이터를 재구성할 수 없는 경우에는 적용을 거절한다.

래퍼는 선택에 걸친 글자 모양마다 글꼴 참조만 바꾼 결과를 계산한다. 선택 밖의 글자 모양, 문단 내용, 공유 리소스가 계획과 다르면 편집을 복원한다. 실제 변경은 기존 Editing/Host 이력에 한 건으로 기록한다.

## 재현 명령

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/fonts-target --test native_body_fonts
```

준비된 Windows GNU 도구로 현재 래퍼와 편집기를 컴파일하고 고정 엔진 캐시를 링크했다. `build/rhwp-wrap/fonts-editor-tests.exe --nocapture`는 1건 통과했다. 테스트는 한글·이모지·라틴 혼합 문단의 3..8 바이트를 선택해 일곱 참조 중 한글 및 라틴 참조를 변경한다. 선택 안팎의 글꼴과 밑줄, 잘못된 UTF-8 바이트 경계 및 오래된 리비전 거절, 빈 범위와 동일 값 처리, HWP·HWPX 저장·재열기 후 같은 범위 재편집, Undo/Redo를 확인했다.

범위 보호 검사에서 이모지 중간으로 시작하거나 끝나는 범위, 역순 범위, 문단 길이를 넘는 범위, 존재하지 않는 문단을 거절했다. 모든 거절 뒤 두 형식의 저장 바이트가 편집 전과 일치했다. Undo 다음에 잘못된 범위를 다시 적용해도 Redo가 유지됐으며, Undo와 Redo의 저장 바이트는 각각 원본과 글꼴 적용 직후 결과에 일치했다.
