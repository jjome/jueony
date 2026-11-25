# NR-13 A026 · 인접 일반 본문 구역 합치기 승인

기준 `cfdc99b3`. 공식 256패치 엔진 `2d33cc40da36477e`의 동일 Windows GNU 오프라인 캐시와 2GiB 링크 가드를 사용했다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다.

`preview_section_merge`는 편집기 인스턴스, 문서 리비전, 오른쪽 구역 번호 및 양쪽 구역의 변경 전 모델을 묶는다. 문단 경계와 실제 인접 쪽은 지문 계산 시 확인한다. `apply_section_merge`는 같은 문서 리비전과 경계 지문을 다시 확인하고 기존 수동 합치기 포트를 호출한다. 승인 폐기는 이력을 만들지 않는다. 표·책갈피·각주·다단을 다루는 기존 보호를 재사용했다. 메뉴와 엔진 패치는 변경하지 않았다.

합성 HWP·HWPX의 앞뒤 문단, 별도 용지의 다음 구역, 같은 형식 새 사본 저장·재열기, 단일 Undo와 취소·stale를 검사한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --target-dir build/b178-vendor/wrapper-target `
  --test native_section_merge -- --test-threads=1 --nocapture
```

원시 로그는 `build/a026-approved-section-merge/test.log`에 있다. 실제 HWND와 전체 테스트 스위트는 이 표적의 범위 밖이다.

Windows GNU 표적 1개 통과, 실패 0, 실행 1.34초. 합친 뒤 앞문단과 뒤 문단 및 별도 용지의 다음 구역을 보존했고, Undo 한 번으로 원본 바이트와 전체 5쪽 투영을 복원했다.
