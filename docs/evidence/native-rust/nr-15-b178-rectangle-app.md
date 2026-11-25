# NR-15 B178 · 앱 Rectangle 한 축 변경

기준 `9070baac`. 검증된 vendor/래퍼 변경 `f8653ab0`을 전용 통합 브랜치에 이식했다. 앱은 `rectangle_selection`에서 현재 문서 버전과 물리 쪽의 직접 Rectangle 소유자 및 저장 치수를 캡처한다. `resize_rectangle_axis`는 적용 전 대상을 대조하고, 갱신 후 같은 쪽에서 같은 소유자와 예상 치수를 확인한다. 실패하면 기존 체크포인트를 복원한다. 실제 변경 하나에 Undo 항목 하나가 기록된다.

기존 P 키 Rectangle 속성창에서 HWPUNIT 너비·높이 중 하나를 승인할 수 있다. 승인 시 탭과 현재 보이는 선택을 다시 확인한다. 동일한 값과 취소는 편집을 만들지 않는다. 일반 그림·다른 도형·공용 AI 메뉴의 명령은 변경 범위에 없다.

공식 엔진 `2d33cc40da36477e` 256패치와 소스 2,117개를 독립 사본과 대조했다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 기존 전용 256패치 캐시를 사용했다.

Windows GNU Rust 1.93.1, 오프라인, 단일 잡에서 다음 두 검사가 통과했다.

```powershell
cargo check --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_rectangle_resize -- --test-threads=1 --nocapture
```

앱 서비스 표적 1개 통과, 실패 0. HWP·HWPX의 너비·높이 각각에 대해 잘못된 쪽·소유자, 0 입력, 오래된 버전, 동일값 무변경, 동일 형식 저장·재열기, 위치·채움·선 보존, 단일 Undo/Redo를 확인했다. 테스트 실행은 1.06초였다. 링크 직전에 가용 메모리 2GiB 확인을 적용했다. 격리 HWND 회귀의 취소 기대값을 갱신했고, 이번에는 그 표적과 `--all-targets`를 실행하지 않았다.

로그는 `build/b178-vendor/app-manifest.log`, `build/b178-vendor/app-bin-check.log`, `build/b178-vendor/app-service-target.log`에 있다.
