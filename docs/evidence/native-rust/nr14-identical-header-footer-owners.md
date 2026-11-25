# NR-14 같은 문구를 가진 머리말·꼬리말 소유자

기준 `03ccd621be97bf889aa6aad6d71ce1813e1640e7`, 후보 `codex/nr14-header-page-03ccd621`. 준비 엔진 `2d33cc40da36477e`의 256개 패치 SHA-256을 대조했다.

두 구역 각각에 같은 텍스트의 독립 머리말과 꼬리말을 선언한다. 첫 구역의 편집 대상과 승인 토큰을 잡고 셋째 쪽의 둘째 구역으로 이동한다. 테스트는 기존 수동 적용 포트와 Agent 승인 포트가 첫 구역의 대상을 거절하는지 확인한다. 둘째 구역의 현재 소유자를 편집해 같은 형식으로 재열고 양쪽 소유자와 텍스트를 비교한다. 본문 캐럿과 표시 쪽, 원본, 거절 시 빈 Undo, 성공 시 단일 Undo도 검사한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests preview::agent_header_footer::tests -- --nocapture --test-threads=1
```

폐기용 프로필과 로그는 작업트리의 `build/rhwp-wrap/nr14-header-03ccd621` 아래에 있다. 이 표적은 미리보기 편집 포트를 직접 호출한다. 모달을 연 채 HWND를 조작하는 시험, 두 쪽이 하나의 상속 정의를 공유하는 경우, 독립 한글 앱은 이 사례에 포함하지 않는다.

표적 5건이 통과했다. 새 회귀는 HWP/HWPX의 머리말·꼬리말 네 조합에서 모두 기존 보호가 작동함을 확인했다. 서로 다른 소유자가 같은 텍스트를 가진 경우에는 제품 코드 수정 없이 회귀 검사만 추가했다. 실행 로그는 `owners.log`이다.
