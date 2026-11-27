# R04 · 중첩 캡션 방향의 네이티브 공개 타입

기준 `8aeb238af667770508e45f3e3fd18cffcb2103f9`. 네이티브 문서 모델이 `NestedCaptionDirection`과 `NestedVerticalCaption`을 정의한다. 위·아래·왼쪽·오른쪽 variant 및 기존 trait를 유지했다. 읽기·교체 어댑터는 네 방향을 래퍼 타입으로 명시 변환한다. 두 메서드에서 래퍼가 반환하는 값은 본문 문자열과 변경 여부이므로 반환 방향을 변환하는 경로는 없다.

공용 메뉴·Agent·매크로의 호출, 편집 오류·소유 검증, 원본 파일 형식과 문장 검증 predicate는 그대로다.

```powershell
& $fileTestExe --exact korean_caption_recording_hwp_hwpx --nocapture
& $windowTestExe --exact window::window_selection_read::tests::native_n006_edits_positioned_caption_after_approval --include-ignored --test-threads=1 --nocapture
& $windowTestExe --exact window::window_selection_read::tests::native_n038_records_and_replays_split_top_caption --include-ignored --test-threads=1 --nocapture
& $windowTestExe --exact window::window_selection_read::tests::native_n038_records_and_replays_spaced_bottom_caption --include-ignored --test-threads=1 --nocapture
```

파일 타깃은 `manual_nested_caption_end`이며 격리 창은 `native-isolated-desktop-tests,model-loopback-tests`를 사용한다. `git diff --check`를 통과했다. Cargo·링크·HWND와 main·upstream 수정은 수행하지 않았다.
