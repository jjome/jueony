# G038 Win32 문단 스타일 관리의 위·아래 이동

기준 `6eb300b2895c866c14a6a4590eceaf6dfccf7348`. 준비 엔진 `51a97fdb577378f1` 및 기존 오프라인 Cargo 캐시를 재사용했다. [선행 Rust 래퍼 검증](g038-wrapper-style-order.md)에 이어 기존 이름 변경 메뉴와 대화상자를 문단 스타일 관리로 확장했다.

이름 입력과 별도로 위·아래 버튼은 선택한 정의를 표시 순서의 인접한 정의와 교환한다. 스타일 ID 0 또는 ID 사이에 표시되지 않은 정의가 있으면 해당 방향을 비활성화한다. 이동 직전 탭·업무·본문 선택·문서 리비전과 두 스타일의 기존 ID 및 표시 이름을 대조한다. 거절 시 창에 오류를 표시하고 입력 필드와 선택을 유지한다. 실제 편집은 `record_optional_change`를 거쳐 한 이력 항목이 된다. 특수 영역 및 불투명 레코드의 지원 경계는 기존 래퍼에 따른다.

합성 일반 본문을 HWPX로 정규화한 뒤 HWP·HWPX 원본을 각각 만들어 실제 Win32 메뉴에서 열었다. 두 형식 모두 취소와 오래된 본문 선택을 재현했다. 거절 직후 대화상자가 열려 있고 이름과 텍스트 선택이 유지되며 원본 리비전이 유지됐다. Undo를 보내도 이력이 없었다. 이어 위·아래 이동을 각각 실행하고 별도 저장본을 새 편집기에서 열어 두 스타일의 순서, 서로의 다음 스타일, 두 문단의 스타일 참조와 원문을 확인했다. 각 이동 직후 리비전은 1 증가했고, Undo 한 번으로 원래 상태를 재열었으며 두 번째 Undo는 무변경이었다. 입력 파일 바이트는 일치했다.

격리 Windows 데스크톱, 합성 문서, 격리 `TEMP/TMP/APPDATA/LOCALAPPDATA`로 실행했다. 다음 명령의 `<filter>`를 표의 필터로 바꾼다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --bin jueony-editor-native --features native-isolated-desktop-tests <filter> -- --nocapture
```

| 필터 | 결과 | 로컬 로그 |
| --- | --- | --- |
| `g038_native_style_order` | 1건 통과. 두 형식, 두 방향 및 각 1회 Undo | `build/g038-win32/g038-final.log` |
| `native_paragraph_style_rename` | 1건 통과 | `build/g038-win32/rename.log` |
| `g020_default_style_shortcut` | 1건 통과 | `build/g038-win32/g020.log` |

글자 스타일 N012의 동작, 특수 영역 편집, 독립 한글 재열기는 이번 Win32 검증 범위 밖이다.
