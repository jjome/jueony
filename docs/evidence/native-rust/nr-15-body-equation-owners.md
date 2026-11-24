# NR-15 / B074 본문 수식 읽기와 소유자 선택

`Jueony::page_layout`의 `DocumentPage::equations`는 엔진이 렌더링한 본문 직속 수식의 원래 스크립트, 페이지 DIP 경계, `BodyObjectAddress`를 노출한다. `DocumentPage::equation_at(x, y)`는 페이지 좌표에서 수식을 조회한다. 소유자는 해당 레이아웃을 읽은 문서 버전에 속한다.

렌더 노드의 구역·문단·컨트롤 주소가 실제 본문 수식과 일치하는지 확인하며, 원본 스크립트가 렌더 스크립트와 일치하고 엔진 SVG 조각이 생성된 경우만 투영한다. 중첩 표·글상자·각주·미주와 본문 밖 영역은 제외한다. 이 범위는 렌더 트리 기반 읽기와 히트 테스트까지다. Win32 수식 픽셀 출력, 마우스 명령 연결과 수식 편집은 후속 범위다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --test native_equation_owners
git diff --check
```

고정 엔진으로 만든 `equation-owners.hwpx`는 한 문단의 한국어·보조 평면 문자와 `1 over 2`, `sqrt {3}` 두 수식을 담는다. 통합 테스트는 HWP와 HWPX에서 두 경계의 중앙을 각각 조회해 스크립트와 구별되는 소유자를 확인하고, 본문 개체 인벤토리의 주소와 비교한다. 저장 바이트가 읽기 전후 동일하고 동일 형식 재열기 후 수식의 스크립트·경계·소유자가 유지되는지 검사한다.

[검증된 Windows GNU 캐시](nr-15-picture-selection-resize.md)와 현재 wrapper·editor를 링크한 `rustc --test apps/editor-native/tests/native_equation_owners.rs` 실행에서 1건이 통과했다. 이 테스트 한 건이 HWP와 HWPX를 모두 검사한다.
