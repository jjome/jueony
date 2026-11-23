# NR-15 / B065·B178 본문 PNG를 글자처럼 취급

지원 범위는 본문 직속에 떠 있는 캡션 없는 정적 PNG다. `Document::make_body_png_inline(PictureAddress)`는 해당 그림을 기존 제어 위치에 그대로 두고 엔진의 `treatAsChar` 배치로 전환한다. 문단을 기준으로 배치하고 부유 오프셋을 0으로 맞춘다. 보호·잠금이 걸린 그림은 편집 범위에서 제외한다. 기존에 인라인인 그림은 변경 없이 성공한다.

전환은 원본 구역을 재구성할 수 있을 때만 허용한다. 엔진 변경 후에는 저장 모델에서 허용된 앵커 속성과 파생 레이아웃 이외의 변경이 발생했는지, 편집된 그림이 본문 영역에 온전히 배치됐는지 확인한다. 검사 실패 시 편집 스냅샷을 복원한다.

`Jueony::make_body_png_inline(version, owner)`로 현재 문서 버전과 본문 개체 주소를 전달한다. 실제 전환은 하나의 Undo 항목을 만든다. 해당 버전의 그림 주소가 필요하며 이 후보는 런타임 Win32 메뉴를 추가하지 않는다.

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --lib rhwp::pictures
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --test native_picture_placement
git diff --check
```

실제 실행은 [검증된 Windows GNU 캐시](nr-15-picture-selection-resize.md)와 현재 소스를 `rustc --test`로 링크했다. Wrapper 그림 테스트 세 건이 통과했다. 새 테스트는 HWP와 HWPX에서 각각 기본 부유 그림을 열고, 보조 평면 문자 뒤 제어 위치와 원본 이미지·크기를 유지한 채 인라인으로 전환했다. 저장·재열기 후 본문과 원본 PNG 바이트, 40×20 DIP 경계 및 본문 내 배치를 확인하고 체크포인트를 복원해 이전 직렬화 바이트와 비교했다.

Editor 통합 테스트 `making_floating_png_inline_preserves_both_formats_and_uses_one_undo` 1건이 통과했다. `floating-png.hwpx`는 본문 `앞🙂뒤`에서 보조 평면 문자 바로 뒤에 3000×1500 HWPUNIT의 부유 PNG가 있는 엔진 생성 파일이다. HWP/HWPX 각각에서 잘못된 주소와 이전 리비전이 거절됐고, 실제 전환은 버전을 한 단계 올렸다. Undo 한 번으로 전환 전 바이트를, Redo 한 번으로 전환 후 바이트를 복원했다.
