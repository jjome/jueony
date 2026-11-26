# NR-11 N022 양쪽 여백 복합키 델타

기준 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`. 기존 N022 기록은 Ctrl+F7로 양쪽 여백을 1pt 늘리고 Ctrl+F8로 1pt 줄이는 동작을 명시한다. 네이티브 `measure_shortcut`에서는 두 부호가 반대였다. 키 매핑만 교환했다. Ctrl+Alt 조합, 들여쓰기, 선택 범위, TSF 및 표/특수 스토리 가드는 유지했다.

작업트리의 `build/n022-repeat-margin/source-probe.ps1`로 기준과 후보 Rust 소스의 두 매핑을 읽어 계산했다. 400 단위에서 Ctrl+F7을 두 번 누르는 경우 기준 계산은 200→0, 후보 계산은 600→800이다. 이 로그는 소스 수준 비교이며 키 메시지, 래퍼 저장 및 실제 한글의 재현 결과는 아니다.

기존 격리 표적의 키 입력을 수정해 양형식에서 정상 증가 두 번(두 번째는 반복 플래그)과 감소, Undo/Redo 및 재열기, 단일 문단 역선택과 표 셀 보호를 대조하도록 했다. 이 개정의 GUI 링크와 표적 실행은 순서 조정 이후가 필요하다.

```powershell
cargo test --offline --locked -j 1 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native -- g021_paragraph_measure_keys_roundtrip_and_preserve_input_target --nocapture
cargo test --offline --locked -j 1 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native -- n022_margin_chords_preserve_table_cell_and_body --nocapture
```

G020 소비자 표적 `g020_default_style_shortcut_roundtrips`도 기존 +200 검사를 Ctrl+F7로 실행하도록 수정했다. 이 표적에서 양쪽 여백, 여백만 되돌리는 Undo, 이어지는 스타일 Undo/Redo 기대값은 그대로다. 전체 앱 소스의 F7/F8 참조에서 Ctrl+Alt 오른쪽 여백과 Ctrl+Shift+F7 참고 자료 포커스는 별개 경로임을 확인했다. 위 두 표적과 G020 표적은 #17 통합 실행 대기다.
