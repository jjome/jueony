# NR-14 본문 각주 이전·다음 이동

`9671605d` 기준에서 독립 기능 `12ab021a9056ec5a8452dcc056cfa1438c880b20`을 검증했다. **이전 각주로 이동**(1563), **다음 각주로 이동**(1564)은 현재 각주 표시에서 같은 종류의 인접 각주로 이동한다. 대상 주소가 모호하거나 캐럿이 각주 표시 밖이면 이동하지 않는다. 이동은 본문 캐럿과 표시 쪽을 갱신한다.

HWP·HWPX 각각에서 각주와 미주가 섞인 두 쪽의 실제 Win32 메뉴를 실행했다. 요청한 종류의 주석에만 도달하는지, 쪽 간 왕복, 문서 양끝, 본문 포커스와 정확한 소유자, 원본 바이트·리비전 보존과 Undo 항목 미생성을 확인했다. 새 각주 이동, 미주 이동 회귀, 각주 편집 모달, 메뉴 ID 4/4 통과했다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/ad0-memo-navigation/target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native $filter -- --nocapture --test-threads=1
```

필터별 로그는 `build/rhwp-wrap/ad0-memo-navigation/967-footnote-*.log`에 있다. 실제 한글 앱과 물리 키보드·IME는 `NOT_RUN`이다.
