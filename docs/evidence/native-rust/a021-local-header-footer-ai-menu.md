# NR-14 A021 AI 메뉴의 로컬 만들기 승인

기준 `2498296348cddb684429885424125ed6d8eaf4b4`, 구현 `e37ebdf3004dcd65860a8e430e2b16a9bc1be32a`, 후보 `codex/a021-agent-menu-24982963`.

AI 메뉴의 `1669`와 `1670`이 현재 탭의 엄격한 로컬 검토를 `self.model_session`에 준비한다. 공용 `confirm_staged_agent_review`가 승인 후에만 기존 적용 메시지를 예약한다. 소비 시 문서 소유자·탭·리비전·본문 캐럿·표시 쪽을 재확인한다. 기존 직접 선언과 앞뒤 구역의 상속 소유권을 보호한다. 수동 만들기 메뉴와 오류 메시지는 기준 그대로다. 이 경로에는 공급자, 키, 전송 요청이 없다.

정규 바이너리·R10 및 시험 타입 검사가 준비 엔진 `2d33cc40da36477e`의 검증된 256패치 오프라인 캐시에서 통과했다. 타입 검사 외에는 메뉴 enum 전체 중복 유무와 1669·1670·1804–1807의 매핑을 정적으로 확인했다.

```powershell
$common = @('--offline','--locked','--jobs','1','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/n030-body-list/target')
cargo check @common --bin jueony-editor-native --test native_r10_context_boundary
cargo check @common --tests --features native-isolated-desktop-tests,model-loopback-tests
```

로그는 `build/rhwp-wrap/a021-agent-menu-24982963/r10-final.log`와 `type-final.log`에 있다. 신규 Win32 표적 `a021_regular_ai_menu_reviews_local_story_creation`은 HWP/HWPX 실제 메뉴 호출, 취소, 승인 후 쪽 이동 거절, 포커스, 재열기와 단일 Undo를 검사한다. 요청 범위가 타입 확인이므로 앱을 링크하거나 표적을 실행하지 않았다.
