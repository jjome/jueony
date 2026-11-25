# NR-14 본문 각주 편집 대상과 표시 쪽

기준 `712b82875b039322459a7eabfe493806d9dd3b45`, 후보 `codex/nr14-story-owner-712b8287`. 준비 엔진 `2d33cc40da36477e`의 패치 256개를 SHA-256으로 대조했다.

쪽 이동은 표시 쪽만 바꾸고 본문 캐럿을 유지한다. 수정 전 격리 재현에서 이전 쪽 각주의 편집 대상을 화면에 없는 캐럿에서 계속 반환했다. 이제 공용 본문 주석 대상 조회가 표식 위치의 물리 쪽을 현재 표시 쪽과 비교한다. 편집 적용도 같은 조회를 사용하므로 오래된 대상은 변경 없이 거절된다. 주석 간 이동의 기존 포트는 그대로다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests window::window_footnote_test:: -- --nocapture --test-threads=1
```

오프라인 준비 캐시와 폐기용 Windows 프로필을 사용했다. 수정 전과 이후 실행 로그 경로는 작업트리의 `build/rhwp-wrap/nr14-footnote-712b8287/before.log`와 `suite.log`이다.

격리 Win32 표적 13건이 통과했다. 새 회귀는 HWP/HWPX에서 숨은 캐럿과 이전 소유자를 거절하고, 같은 형식 사본을 다시 열어 두 각주의 소유 및 텍스트와 디스크 원본을 비교한다. 거절은 리비전이나 Undo를 바꾸지 않았다. 탐색 시험 자료에서 실제 텍스트 변경은 기존 포트가 `Unsupported`를 반환했다. 성공 편집과 단일 Undo는 기존 양형식 각주·미주 모달 시험에서 해당 편집용 자료로 확인했으며 본문 복귀, 포커스, 인접 주석도 검증했다.
