# N012 Win32 일반 본문 글자 스타일과 저장 모양 참조

기준 `1cd88295e8615f9cf4e2f6f61dec4c8741aaf595`. 준비 엔진 `51a97fdb577378f1`, Windows GNU Rust 1.93.1, 기존 오프라인 Cargo 캐시와 격리 데스크톱을 사용했다.

기존 Win32 글자 스타일 메뉴에서 문서에 이미 저장된 글자 스타일 `쪽 번호`를 골랐다. 한 문단의 `앞한🙂끝`에서 anchor 10, caret 3의 UTF-8 역선택 `한🙂`에 적용했다. 바로 아래 이웃은 별도 문단이다. 문단 스타일 ID 0을 글자 스타일로 보내는 공개 포트 호출은 `InvalidRange`였다. 메뉴 취소나 메뉴가 열린 사이 범위 변경은 리비전을 바꾸지 않았고 Undo 이력을 만들지 않았다.

HWP와 HWPX 저장본을 매번 별도 편집기로 재열었다. HWP는 재열기 후 HWPX로 별도 직렬화한 XML에서 저장 ID를 읽었고 HWPX도 같은 대조 경로를 사용했다. 두 선택 글자의 `charPrIDRef`만 스타일 선언의 정확한 ID가 됐다. 양끝 글자와 이웃 문단의 글자별 ID 및 원문, 문단 스타일 ID, 전체 스타일·글자 모양·문단 모양·글꼴·테두리 선언을 대조했다. 같은 메뉴 선택의 재적용은 이력을 만들지 않았다. Undo 한 번 후 원래 글자별 ID가 다시 저장됐고 두 번째 Undo는 무변경이었다. 원본 파일 바이트도 유지됐다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --bin jueony-editor-native --features native-isolated-desktop-tests n012_native_body_character_style -- --nocapture
```

최종 소스의 Win32 표적 1건 통과. 두 형식의 적용·재열기·Undo를 한 검사에서 실행했다. `TEMP/TMP/APPDATA/LOCALAPPDATA`는 `build/n012-body/profile`, 로그는 `build/n012-body/win32-final.log`에 있다.

특수 영역과 G039, 독립 한글 비교는 이번 실행 범위 밖이다. 테스트와 근거를 추가했으며 제품의 기존 메뉴 연결을 재사용했다.

## 127차 메뉴가 열린 동안 바뀐 글자 모양 참조

같은 이름·ID를 가진 글자 스타일이 다른 글자 모양을 참조하는 합성 파일을 만들었다. 기존 파일의 글자 스타일 메뉴가 열린 동안 같은 경로를 교체했다. HWP·HWPX 모두 열린 메뉴의 이전 선택을 거절했고 리비전이 유지됐다. 새 파일을 다시 열어 메뉴를 새로 띄웠을 때 현재 참조가 적용됐다.

실제 저장·재열기로 역선택 두 글자의 ID만 달라졌음을 확인했다. 범위 밖 글자와 이웃 문단, 문단 스타일, 스타일 목록과 참조 리소스는 보존됐다. 한 Undo를 저장해 적용 전 범위를 복원했고 두 번째 Undo는 리비전을 바꾸지 않았다. 이름을 바꿔 둔 교체 전 원본의 파일 바이트도 그대로였다.

정규 260 `ed7cf5317d29dd09`의 Windows GNU 봉인 앱에서 `window::window_body_style::tests::n012_reopened_character_style_menu_uses_repointed_shape_in_both_formats`가 실제 1건, 종료 0이었다. 시험 후보 `bd6c193380285a070c512f657174377ccffd0a97`, 봉인 EXE SHA-256 `baa1f5ed26201bd211cd9cd82813c0f0cf9738491ee1ceb9c1c88626a94600c1`, `actual/results.json` SHA-256 `91514ef4637f3494f7c1bc0048ceea13ce7e6840a04bfadf9c55792b57e95907`. 원시는 격리 `build/nr26/batch127-app-retry/app`에 있다. 이번 통합에는 시험과 검증 근거가 포함됐다.
