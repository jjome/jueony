# NR-11 A039 선택한 본문 문단에 저장 스타일 적용

## 소비자 계약

- `Jueony::paragraph_style_declarations(version)`는 버전을 확인하고 문서에 저장된 문단 스타일의 ID와 표시 이름을 반환한다. 문자 스타일, 주소 범위를 넘는 ID, 문단·글자 모양 참조가 없는 정의는 목록에서 제외한다. 같은 이름은 문서 내부 ID로 구분한다.
- `Preview::capture_body_style_selection()`는 한 일반 본문 문단 안의 비어 있지 않은 선택을 캡처한다. 소비자는 `current`를 현재 ID로, `declarations`를 선택 항목으로 사용한다.
- 목록에서 선택한 ID를 같은 Preview의 `apply_body_style_selection(captured, style_id)`에 전달한다. 다른 Preview 또는 오래된 문서 버전은 `StaleVersion`, 달라진 선택 범위나 목록에 없는 ID는 `InvalidRange`다.
- 적용 단위는 선택이 속한 문단 전체다. 선택한 글자만의 직접 서식을 변경하는 명령과 적용 범위가 다르다. 적용 시 캐럿·선택 앵커를 유지하고, 한 편집으로 기록한다. 현재 스타일을 다시 고르면 편집 이력과 버전이 유지된다.

래퍼는 기존 스타일 적용 경로를 사용해 스타일 연결을 갱신한다. 문단의 직접 모양과 각 글자 구간의 직접 서식은 유지하고, 스타일에 연결된 글자 모양은 대상 스타일을 따른다. 대상이나 원래 스타일의 모양 참조가 없으면 거절한다. 공용 Window에 표시용 선택기를 연결하는 단계가 남아 있다.

## 검사 명령

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/style-selection-target --lib paragraph_alignment
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/style-selection-target --bin jueony-editor-native body_style_selection
```

준비된 Windows GNU 도구와 기존 고정 엔진 캐시를 사용했다. `build/rhwp-wrap/style-selection-wrapper-tests.exe paragraph_alignment --nocapture` **7건 통과**. 잘못된 글자 모양 ID를 주입한 스타일은 목록에서 제외됐으며, 직접 적용도 거절했다. 문단과 문서 리소스가 유지됐다.

`build/rhwp-wrap/style-selection-windows-tests.exe body_style_selection --nocapture` **1건 통과**. Windows Preview에서 `앞한📝끝`의 `한📝`을 선택해 저장된 `본문` 스타일을 적용했다. 캐럿과 선택 앵커, 직접 가운데 정렬, 이모지에만 적용된 밑줄이 유지됐다. 두 형식 모두 저장·재열기 뒤 같은 스타일 ID와 직접 서식을 확인했다. 이전 버전, 달라진 선택, 잘못된 ID를 거절했고 동일 값과 Undo/Redo도 확인했다.
