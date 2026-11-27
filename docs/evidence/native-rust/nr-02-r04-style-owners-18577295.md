# R04 · 문단 스타일 소유자 조회의 네이티브 값

기준 `185772952c5463fbe40fe0692b2f07a5a7d322e6`. `Jueony::paragraph_style_owners`는 네이티브 `ParagraphStyleOwners`를 반환한다. 어댑터에서 엔진 본문 주소를 `Paragraph`로 옮기며 두 목록의 순서와 개수를 보존한다. 다음 스타일 참조 ID는 그대로 넘긴다. 문단 주소의 표시 번호, 문서·개정 검사, 기존 오류 변환과 스타일 이름 변경 승인 비교는 동일하다.

기존 N011/A009 대조는 두 형식에서 승인·거절, 원본과 스타일 참조 보존, 저장 사본 재열기 및 Undo를 검사한다.

```powershell
& $testExe --exact agent_review::style_rename_tests::a009_synthetic_style_rename_approval_readback --test-threads=1 --nocapture
& $testExe --exact window::window_model_agent_test::window_agent_bookmark_test::line_numbers_winhttp_test::native_openai_a009_style_rename_winhttp --include-ignored --test-threads=1 --nocapture
```

`git diff --check`를 통과했다. Cargo·링크·HWND는 실행하지 않았다. `layout_audit`, main 및 upstream 변경은 없다.
