# NR-13 A028 · 일반 본문 구역 나누기 승인

기준 `4a4f821a`. 공식 준비 엔진 `2d33cc40da36477e` 256패치의 기존 Windows GNU 오프라인 캐시를 사용한다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다.

`preview_section_break`는 편집기 인스턴스와 문서 리비전, 구역이 포함된 UTF-8 본문 캐럿, 변경 전 구역 모델 지문을 묶는다. 폐기하면 편집과 이력이 생기지 않는다. `apply_section_break`는 현재 캐럿과 상태를 다시 확인하고 기존 수동 `insert_section_break`를 호출한다. 기존 지원 범위와 쪽 설정·인접 구역 보존은 수동 포트의 검사와 트랜잭션을 재사용한다. 공용 AI 메뉴나 새 엔진 패치는 추가하지 않았다.

Windows 표적은 양형식에서 승인 폐기, 바뀐 캐럿·편집기·리비전, 표·각주·다단·책갈피 거절을 확인한다. 새 사본 저장과 재열기에서는 현재 설정의 양 구역 상속, 다른 용지의 인접 구역, 기존 쪽 나누기와 인접 쪽 투영을 대조한다. Undo 한 번으로 변경 전 바이트와 투영을 복원해야 한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --target-dir build/b178-vendor/wrapper-target `
  --test native_section_break -- --test-threads=1 --nocapture
```

원시 로그는 `build/a028-approved-section-break/test.log`에 있다. 실제 HWND와 전체 스위트는 이 검증의 범위 밖이다.

Windows GNU 표적 1개 통과, 실패 0, 실행 1.82초. HWP와 HWPX 모두 위 대조를 통과했다.
