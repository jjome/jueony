# N012 Win32 일반 본문 글자 스타일과 저장 모양 참조

기준 `1cd88295e8615f9cf4e2f6f61dec4c8741aaf595`. 준비 엔진 `51a97fdb577378f1`, Windows GNU Rust 1.93.1, 기존 오프라인 Cargo 캐시와 격리 데스크톱을 사용했다.

기존 Win32 글자 스타일 메뉴에서 문서에 이미 저장된 글자 스타일 `쪽 번호`를 골랐다. 한 문단의 `앞한🙂끝`에서 anchor 10, caret 3의 UTF-8 역선택 `한🙂`에 적용했다. 바로 아래 이웃은 별도 문단이다. 문단 스타일 ID 0을 글자 스타일로 보내는 공개 포트 호출은 `InvalidRange`였다. 메뉴 취소나 메뉴가 열린 사이 범위 변경은 리비전을 바꾸지 않았고 Undo 이력을 만들지 않았다.

HWP와 HWPX 저장본을 매번 별도 편집기로 재열었다. HWP는 재열기 후 HWPX로 별도 직렬화한 XML에서 저장 ID를 읽었고 HWPX도 같은 대조 경로를 사용했다. 두 선택 글자의 `charPrIDRef`만 스타일 선언의 정확한 ID가 됐다. 양끝 글자와 이웃 문단의 글자별 ID 및 원문, 문단 스타일 ID, 전체 스타일·글자 모양·문단 모양·글꼴·테두리 선언을 대조했다. 같은 메뉴 선택의 재적용은 이력을 만들지 않았다. Undo 한 번 후 원래 글자별 ID가 다시 저장됐고 두 번째 Undo는 무변경이었다. 원본 파일 바이트도 유지됐다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --bin jueony-editor-native --features native-isolated-desktop-tests n012_native_body_character_style -- --nocapture
```

최종 소스의 Win32 표적 1건 통과. 두 형식의 적용·재열기·Undo를 한 검사에서 실행했다. `TEMP/TMP/APPDATA/LOCALAPPDATA`는 `build/n012-body/profile`, 로그는 `build/n012-body/win32-final.log`에 있다.

특수 영역과 G039, 독립 한글 비교는 이번 실행 범위 밖이다. 테스트와 근거를 추가했으며 제품의 기존 메뉴 연결을 재사용했다.
