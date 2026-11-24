# N013 Win32 사용자 스타일 번호 세션

기준 `75bf17b0604677a9967e21e98986f4761db447a7`. [세션 배정 모델](n013-user-style-shortcut-session.md)을 기존 문단 스타일 메뉴 옆의 **사용자 스타일 번호 배정…** 명령에 연결했다.

번호 입력 후 현재 문서의 유일한 문단 스타일 선언을 ID와 함께 고르거나 배정을 해제한다. 최종 확인 창은 활성 업무, 문서, Ctrl+번호, 기존·새 배정을 표시한다. 기본 확인 버튼은 아니요다. 창은 한 세션 배정만 유지한다. 이미 만료됐거나 다른 문서의 배정을 교체할 때는 이전 세션이 비워진다는 확인을 표시한다. 확인 뒤 문서·선택·탭·업무 및 프로필을 다시 비교한다.

미배정 번호와 다른 문서는 기존 G020 키 처리를 사용한다. 현재 문서의 승인된 번호만 사용자 스타일을 적용한다. 같은 문서의 배정이 오래됐거나 업무가 바뀐 경우 해당 번호는 편집을 거절한다. 배정·재배정·해제는 문서의 Undo 이력을 만들지 않는다. 실제 스타일 변경은 일반 본문 편집의 이력 한 항목이다.

Windows GNU Rust 1.93.1, 고정 엔진 `51a97fdb577378f1`, 오프라인 Cargo 캐시, 격리 데스크톱과 `TEMP/TMP/APPDATA/LOCALAPPDATA`를 사용했다.

실제 메뉴 명령, 네이티브 숫자 입력 창, 스타일 팝업 및 예·아니요 확인 창을 구동했다. HWP와 HWPX 모두 첫 배정 취소, 서로 다른 스타일로 재배정, 중복 거절, 업무 전환, 배정 해제를 확인했다. 결과 파일을 별도 편집기에서 재열어 본문과 스타일 ID를 비교했다. 적용 후 Undo 한 번이 원래 스타일을 복원했고 두 번째 Undo는 무변경이었다. 원본 파일 바이트도 일치했다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --bin jueony-editor-native --features native-isolated-desktop-tests n013_native -- --nocapture
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --bin jueony-editor-native --features native-isolated-desktop-tests g020_default_style_shortcut -- --nocapture
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --lib n013 -- --nocapture
```

N013 Win32 1건, G020 Win32 1건, N013 모델 2건 통과. 로그는 각각 `build/n013-win32/final.log`, `build/n013-win32/g020.log`, `build/n013-win32/model.log`에 있다.

프로세스 재시작 후 배정의 지속 저장, 기관 정책, 스타일 정의 자체의 삭제 UI, 독립 한글 비교는 후속 범위다. 배정 해제와 리비전 변경 후 오래된 배정의 차단을 검사했다.
