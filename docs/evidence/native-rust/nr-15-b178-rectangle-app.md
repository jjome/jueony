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

## 최신 기준 이식 및 격리 HWND 검증

로컬 기준 `f23ddfe0`. 검증한 소스 HEAD는 `d9cadfd8489c981844daf5cc35505cc834c9a351`이다. `git range-diff 9070baac..ba1a11a1 f23ddfe0..48fbdf2a`에서 이식 커밋 5개가 모두 동일했다. 이후 회귀 커밋은 실제 P 속성창 테스트만 확장했다.

동일 준비 엔진 ID `2d33cc40da36477e`, 256패치. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 캐시 `librhwp.rlib` SHA-256 `4e551c6ae8ba8805064a74eab8f8f3729eb3e00d999d15b7e5d794857b2cf406`가 검사 전후 일치했고 엔진은 다시 컴파일하지 않았다.

Windows GNU Rust 1.93.1 오프라인 단일 잡 검증에서 정상 `cargo check --all-targets`가 통과했다. 동일 소스에서 `cargo test --features native-isolated-desktop-tests --bin jueony-editor-native native_basic_rectangle_paints_owner_bounds_in_both_formats -- --test-threads=1 --nocapture`는 1개 통과, 실패 0이었다. HWP·HWPX에서 각 축의 P 키 승인과 취소, 기존 탭·쪽·가시 영역 제한, 위치·채움·선, 단일 Undo/Redo와 저장 재열기를 확인했다. 동일 바이너리에서 `recovery_menu_discards_only_v3_target_with_unusable_companion`도 1개 통과했다. 전체 테스트 스위트와 외부 한글은 실행하지 않았다.

원시 로그는 `build/b178-vendor/integrated-all-targets-final.log`, `build/b178-vendor/integrated-p-hwnd.log`, `build/b178-vendor/integrated-recovery-smoke.log`, `build/b178-vendor/integrated-cache.sha.log`에 있다.
