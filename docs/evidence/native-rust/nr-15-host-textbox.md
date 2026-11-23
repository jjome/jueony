# NR-15 / B072 글상자 Editing·Host 명령

`Jueony::body_object_owners(version, anchor, BodyObjectStory::TextBox)`로 현재 문서 버전의 소유자 주소를 조회한다. `Jueony::body_object_text`로 내부 문단을 읽고, `Jueony::replace_body_object_text`에 동일 버전·소유자·종류·0부터 시작하는 내부 문단 번호·UTF-8 바이트 범위를 전달한다. 변경이 있으면 새 버전과 단일 이력 항목을 만든다. 동일한 텍스트는 같은 버전을 반환한다. 창은 성공한 뒤 받은 버전으로 다시 조회한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --test native_object_stories text_box_edit_is_versioned_and_has_one_history_entry
```

고정 엔진으로 만든 `apps/editor-native/tests/fixtures/object-stories.{hwp,hwpx}`는 본문에 인라인 글상자와 표를 포함한다. 글상자와 표의 두 번째 캡션 문단에 `가😀다`를 각각 넣었다. 표 캡션의 첫 문단에는 기본 자동 번호가 들어 있다.

실제 실행은 검증된 Windows GNU 캐시에 새 wrapper·editor 라이브러리를 링크하고 `rustc --test apps/editor-native/tests/native_object_stories.rs`로 한 건을 실행했다. 두 형식에서 잘못된 소유자·UTF-8 범위와 오래된 버전을 거부했다. 오류 후 출력이 동일했고 이력은 비어 있었다. 정상 변경으로 버전이 1 증가하고, Undo 한 번으로 변경 전 바이트가 복원됐으며 Redo 한 번으로 변경 후 바이트가 복원됐다. 저장·재열기 후에도 소유자 주소와 교체된 한글·보조 평면 문자열이 일치했다.
