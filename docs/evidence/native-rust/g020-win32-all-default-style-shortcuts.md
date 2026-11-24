# G020 Ctrl+1~0 매핑 및 G021 조합 Win32 회귀

기준 `9709a8278485f0fb43b172d80a2184d6a2a8d677`, 고정 엔진 `51a97fdb577378f1`. Windows GNU Rust 1.93.1과 기존 오프라인 Cargo 캐시, 격리 데스크톱과 `TEMP/TMP/APPDATA/LOCALAPPDATA`를 사용했다.

| 입력 | 표시 이름 |
| --- | --- |
| Ctrl+1 | 바탕글 |
| Ctrl+2 | 본문 |
| Ctrl+3–9 | 개요 1–7 |
| Ctrl+0 | 개요 8 |

키마다 시작 스타일이 별도인 합성 HWP·HWPX 원본을 새로 열었다. 기존 Win32 키 디스패치로 각각 적용하고 저장본을 새 편집기에서 재열어 스타일 ID·이름과 문단 모양을 대조했다. 같은 키를 다시 눌러도 추가 리비전이 없었고 Undo·Redo 저장본의 스타일과 여백을 확인했다. 대상의 유니코드 원문·직접 밑줄·선택과 이웃 캡션 스타일·여백·원문을 비교했다.

Ctrl+2의 모달 가드와 활성 TSF 조합에서는 문서 리비전이 바뀌지 않았다. 조합 종료 후 Ctrl+2로 본문 여백을 적용하고 Ctrl+F8을 보내 양쪽 여백이 각각 200 저장 단위 증가하는 G021 결과를 확인했다. Undo 한 번은 여백만 복원하고 본문 스타일을 유지했다. 다음 Undo는 원래 스타일을 복원했다.

합성 HWPX 헤더의 기존 표시 이름만 바꿔 `본문`이 없거나 두 개 있는 시료를 만들었다. 두 형식 모두 Ctrl+2를 거절했고 리비전·선택·Undo 상태를 보존했다. 저장본 재열기에서 선언 개수, 대상과 이웃의 스타일·문단 모양·원문을 확인했다. 모든 입력 파일 바이트는 유지됐다.

수정 전 확대 시험은 HWP Ctrl+0 대상 `개요 8`을 찾았지만 적용을 거절했다. HWPX의 `개요 1`에서도 문단 모양 재생성이 기존 래퍼의 자원 보존 검사와 충돌했다. 일반 문단에서 기본 개요 이름과 선언된 수준이 일치할 때 이미 저장된 문단 모양을 재사용하도록 좁게 수정했다. 원시 스트림·이웃·자원에 대한 검증과 실패 복구는 기존 검사를 사용한다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --bin jueony-editor-native --features native-isolated-desktop-tests g020_default_style_shortcut -- --nocapture
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --bin jueony-editor-native --features native-isolated-desktop-tests g021_paragraph_measure_keys_roundtrip -- --nocapture
cargo test --manifest-path engine/rhwp-wrap/Cargo.toml --offline --locked -j 3 --lib
```

G020 매트릭스 1건(두 형식에서 20개 정상 매핑 및 4개 이름 거절), 기존 G021 1건, 래퍼 112건이 통과했다. 로그는 `build/g020-all/g020-final.log`, `build/g020-all/g021.log`, `build/g020-all/wrapper-lib.log`에 있다.

한컴 실행 파일은 일반 설치 경로와 PATH에서 확인되지 않아 독립 한글 키 비교를 대기 상태로 둔다. Win32 검사는 합성 키 디스패치를 사용했다.
