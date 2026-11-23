# NR-11 A010 저장 모양을 공유하는 새 문단 스타일

`Jueony::create_paragraph_style(version, source_id, name)`는 현재 버전의 저장 문단 스타일에서 글자·문단 모양 ID를 가져와 새 문단 스타일 정의를 추가한다. 반환 값은 `(DocumentVersion, u8)`이며 두 번째 값이 새 스타일 ID다. 현재 선택 문단에 적용된 직접 서식은 정의에 섞이지 않는다. 생성은 한 편집으로 기록하며, 적용은 기존 문단 스타일 명령으로 별도로 한다.

이름은 1~80 UTF-16 단위로, 양 끝 공백이나 제어·줄 구분 문자를 허용하지 않는다. 기존 한글·영문 이름과 정확히 일치하는 이름, 존재하지 않는 원본 ID, 오래된 버전은 거절한다. 이번 네이티브 범위의 중복 검사는 정확한 문자열 비교를 사용한다. 유니코드 정규화 기반 중복 검사는 후속 범위다.

새 정의의 다음 스타일은 자신의 ID다. 기존 문서의 모양, 본문, 스타일 연결, 리소스는 유지된다. 원본 모양 참조를 확인하거나 저장 리소스를 보존할 수 없는 경우에는 실패한다.

## 재현 명령

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/style-create-target --lib paragraph_alignment
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/style-create-target --test native_paragraph_style_creation
```

기존 고정 엔진 캐시와 Windows GNU 도구로 직접 빌드했다. `build/rhwp-wrap/style-create-wrapper-tests.exe paragraph_alignment --nocapture` **8건**, `build/rhwp-wrap/style-create-editor-tests.exe --nocapture` **1건 통과**. HWP와 HWPX에서 새 정의의 저장 모양 참조와 다음 스타일 ID를 재열어 확인했다. 기존 직접 들여쓰기는 본문에 남았고 새 정의에는 섞이지 않았다. 생성 후 별도 적용·재열기와 생성만의 Undo/Redo, 잘못된 이름·중복·ID·리비전 거절을 확인했다.
