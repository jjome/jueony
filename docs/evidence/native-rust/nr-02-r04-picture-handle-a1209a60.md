# R04 · 그림 및 shape 조회의 raw 문서 핸들 제거

기준 `a1209a6055287da31cd3af07c29464a1787deb1e`. `Jueony::picture_document`와 `Host::picture_document`를 제거했다. 세 소비자는 Host의 `current_document`에서 기존 문서 ID와 개정을 확인한 뒤 좁은 어댑터를 호출한다. 파사드에서 반환하는 것은 인라인 PNG의 지문·HWPUNIT 치수, 저장된 스타일 shape ID, 병합 주 셀 문단의 저장 참조다. PNG 인라인 검사, 문단·셀 선택, 오류 변환 및 파일 바인딩은 그대로다.

기존 exact는 양형식 그림 선택·재시작, 스타일의 공유 shape ID 및 병합 원본 shape와 원본 파일 보존을 대조한다.

```powershell
& $testExe --exact window::window_tabs_test::n015_inline_picture_pair_restarts_exact_click_order_in_both_formats --include-ignored --test-threads=1 --nocapture
& $testExe --exact window::window_model_agent_test::window_agent_bookmark_test::style_create_winhttp_test::native_openai_a010_style_create_release_menu --include-ignored --test-threads=1 --nocapture
& $testExe --exact window::window_model_agent_test::window_agent_bookmark_test::delete_test::replace_primary_test::wire_test::native_openai_replace_primary_release_menu --include-ignored --test-threads=1 --nocapture
```

앱 소스에서 `picture_document` 참조가 사라진 것을 확인했고 `git diff --check`를 통과했다. 기존 외부 소비자 fixture의 접근 거절 원인은 비공개 메서드에서 메서드 부재로 바뀐다. Cargo·링크·HWND 및 main·upstream 수정은 수행하지 않았다.
