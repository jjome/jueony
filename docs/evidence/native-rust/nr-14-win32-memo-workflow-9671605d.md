# NR-14 G128 점 메모 연속 사용자 경로

기준 `9671605d`의 격리 Win32에서 HWP·HWPX 각각 **본문 메모 찾기 → 수정 → 저장·재열기 → Undo → 재저장·재열기**, 그리고 **찾기 → 삭제 → 저장·재열기 → Undo → 재저장·재열기**를 실행했다. 두 흐름 모두 둘째 쪽에서 작성자로 찾은 같은 메모를 대상으로 삼았다. 수정 후 동일 주소·작성자·앵커와 이웃 메모를 확인했고 삭제 후 이웃 메모를 대조했다. 두 Undo 뒤에는 전체 메모 목록 및 관련 본문을 원본과 대조했다. 검색 취소·결과 없음, 쪽 이동과 경계, 원본 바이트·버전 보존, 포커스 검사도 같은 필터 안에서 통과했다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/ad0-memo-navigation/target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native native_point_memo_search_and_navigation_preserve_both_formats -- --nocapture --test-threads=1
```

결과는 1/1 통과이며 로그는 `build/rhwp-wrap/ad0-memo-navigation/967-native_point_memo_search_and_navigation_preserve_both_formats.log`다. 실제 한글 앱과 물리 키보드·IME는 `NOT_RUN`이다.
