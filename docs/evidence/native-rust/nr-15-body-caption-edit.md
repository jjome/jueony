# NR-15 본문 표·그림 캡션 텍스트

B079의 기존 캡션 문단 조회와 평문 범위 교체를 지원한다. `Document::body_objects`에서 캡션 문단 수와 `BodyObjectAddress`를 얻는다. `Document::body_caption_text(owner, paragraph)`로 읽고 `Document::replace_body_caption_text(owner, paragraph, bytes, replacement)`로 교체한다. 소유자는 현재 리비전의 본문 직속 표 또는 그림이다. 내부 문단 번호는 0부터 시작하고 범위는 조회 텍스트의 UTF-8 바이트 오프셋이다. 정상 반환값은 변경 여부다. 통합 창은 실행 전에 소유자와 리비전을 확인하고 실제로 변경되면 레이아웃을 다시 조회한다.

쓰기 범위는 잠기지 않은 개체의 기존 평문 캡션 문단이다. 자동 번호 등 제어가 있는 문단은 조회할 수 있다. 캡션 생성·삭제, 방향·간격 변경, 번호 제어가 있는 문단 편집, 중첩 개체와 도형 캡션은 후속 범위다.

## 재현 및 로그

```powershell
cargo test --offline --locked --jobs 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --lib rhwp::objects::tests
git diff --check
```

실제 실행은 [PNG 검증](nr-15-picture-selection-resize.md)과 동일한 Windows GNU 엔진 캐시 및 Rust 1.93.1을 사용해 `rustc --test --crate-name rhwp_wrap engine/rhwp-wrap/src/lib.rs`로 빌드한 뒤 `rhwp::objects::tests`로 필터링했다.

```text
test rhwp::objects::tests::textbox_and_equation_are_reported_after_same_format_reopen ... ok
test rhwp::objects::tests::edits_only_the_addressed_text_box_in_both_formats ... ok
test rhwp::objects::tests::edits_only_the_plain_caption_of_its_table_or_picture ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 39 filtered out
```

캡션 테스트는 표·PNG 각각에 대해 HWP/HWPX 파일을 열고 한글과 보조 평면 문자를 교체한다. 실제 엔진 쓰기 직후 갱신된 문장을 확인한 뒤 실패를 주입해 저장 바이트 복원을 검증했다. 같은 형식의 정상 저장·재열기에서 새 캡션, 자동 번호가 있는 인접 캡션 문단의 텍스트, 본문, 개체 목록과 원본 PNG 바이트를 확인했다. 실제 한글 앱 비교는 남아 있다.
