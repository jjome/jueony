# NR-18 N015 복수 개체 선택 복원의 네이티브 경계

고정 기준은 `51f9ca1187da1deb2822d87fdb4275bfe1e4f96a`다. 해당 기준에서 PNG 렌더 항목은 `Option<BodyObjectAddress>`를 제공하고, 선택 복원에는 그중 직접 본문 인라인 PNG의 유효한 주소가 필요하다. 수식, 글상자와 지원 단순 사각형은 직접 본문 `BodyObjectAddress`를 제공한다. 선택은 현재 문서 버전·쪽에 속하는 개별 포커스다. 포인터 진입은 이전 그림·수식·글상자·사각형 포커스를 먼저 지운다. 선택된 글상자를 다시 P로 열 때 복원하는 모달 내부 범위는 개체 자체나 여러 개체의 동시 선택과 별도다. 수식과 사각형의 여러 개체 순서·활성 개체를 복원하는 저장 계약은 이 기준에서 확인되지 않았다.

검증 범위는 같은 PNG 자산을 쓰는 두 인라인 그림 중 사용자가 마지막으로 선택한 정확한 주소다. 실제 창에 클릭과 Ctrl+클릭을 보내 단일 선택 경계를 확인하고, 정상 종료 후 새 프로세스에서 마지막 그림의 강조만 확인한다. 같은 파일 바이트를 다른 경로의 탭으로 열었을 때와, 마지막 그림의 경계는 같아도 원래 파일의 다른 그림을 바꾼 경우를 비교한다. 같은 경로를 여러 탭으로 중복 여는 경우의 탭 인스턴스별 독립성은 이 검사 범위가 아니다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native picture_boundary
```

Windows GNU Rust 1.93.1, 기존 준비 엔진, 격리 Windows 데스크톱과 합성 업무 프로필을 사용했다.

최종 `picture_boundary` Win32 검사 2건과 기존 `native_inline_picture_highlight` 회귀 1건이 통과했다. 양형식에서 Ctrl+클릭은 두 그림을 함께 유지하지 않고 마지막 선택으로 교체했다. 그 상태만 독립 프로세스에서 복원됐다. 같은 바이트라도 다른 경로의 탭은 강조 없이 열렸고, 원래 탭으로 돌아오면 기존 강조가 유지됐다. 마지막 그림의 경계를 유지한 채 다른 그림만 넓힌 파일도 이전 선택을 거절했다. 원본과 검사에서 바꾼 파일의 바이트를 비교했다.

로그는 `build/rhwp-wrap/nr18-n015-bin-picture_boundary.log`와 `build/rhwp-wrap/nr18-n015-bin-native_inline_picture_highlight.log`에 있다. 제품 코드 변경은 없다. 복수·혼합 개체 복원, 그룹·수식·사각형의 독립 재실행과 물리 입력 및 한글 2024 비교는 검증하지 않았다.
