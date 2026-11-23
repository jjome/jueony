# NR-15 본문 직속 글상자 텍스트

B072의 본문 직속 글상자 문단 조회 및 부분 교체를 검증했다. `Document::body_text_box_text(owner, paragraph)`로 조회하고 `Document::replace_body_text_box_text(owner, paragraph, bytes, replacement)`로 교체한다. `owner`는 현재 리비전의 `BodyObjectAddress`이며, 내부 문단 번호는 0부터 시작한다. 범위는 현재 텍스트의 UTF-8 바이트 오프셋이다. 정상 반환값은 변경 여부다. 통합 창은 편집 직전에 선택 리비전과 주소를 다시 확인하고 변경된 경우 레이아웃을 재조회한다.

쓰기 가능 범위는 잠기지 않은 글상자의 평문 문단이다. 엔진 글상자 편집 경로를 사용한 뒤 선택 범위 바깥의 문자 서식, 문단 속성, 대상 구역의 나머지 구조, 다른 구역과 문서 자원을 비교한다. 편집 후 검사가 실패하면 엔진 스냅샷을 복원한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --lib rhwp::objects::tests
git diff --check
```

[PNG 검증](nr-15-picture-selection-resize.md)과 같은 Rust 1.93.1·검증된 Windows GNU 엔진 캐시를 링크한 `rustc --test --crate-name rhwp_wrap engine/rhwp-wrap/src/lib.rs`의 `rhwp::objects::tests` 필터에서 2건 통과했다. HWP와 HWPX 각각에서 그룹과 별도 도형, 본문이 있는 문서를 열고 글상자 안의 보조 평면 문자 한 개를 한글과 다른 보조 평면 문자로 교체했다. 같은 형식으로 저장·재열기 후 소유자 주소, 새 글상자 문자열, 본문과 개체 목록을 확인했다. 두 형식에서 잘못된 범위·그룹 주소 오류 후 출력이 바이트 단위로 동일했다.

같은 테스트에서 엔진 쓰기 직후 새 텍스트를 확인하고 보존 검사 실패를 주입했다. HWP/HWPX 각각에서 `EditFailed`가 반환되고 편집 전 저장 바이트와 조회 텍스트가 복구됐다. 복구 후 같은 주소의 정상 편집과 저장·재열기도 통과했다. 실제 한글 앱 비교는 남아 있다.
