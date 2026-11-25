# NR-10 G119 붙여넣기 메뉴와 CF_HTML 문자 조각

기준은 `5580297ed2e8cafdb40742e6237043e46182bec3`이다. 제한된 인라인 HTML에서 기존 XML 기본 엔티티, 숫자 문자 참조와 `&nbsp;`에 더해 `&hellip;`과 `&mdash;`를 해석한다. 모르는 이름은 계속 거절한다. 이미 이스케이프된 엔티티 철자는 일반 텍스트로 남는다. CF_HTML 오프셋은 변환 전 원본 바이트를 기준으로 검증한다.

격리 HWND의 실제 붙여넣기 `WM_COMMAND`에 합성 CF_HTML을 연결했다. 두 형식의 정·역 한 문단 선택에서 손상된 UTF-8, 잘린 HTML, 과대 입력, 표와 그림 단독 입력을 거절하고 선택 방향·캐럿·리비전·디스크 원본과 Undo를 비교한다. 정상 조각은 숫자 이모지 참조와 이름 있는 문장부호를 포함하며, 굵기 범위와 한 번의 Undo/Redo를 저장·재열기에서 확인한다. 표 셀 및 여러 문단 HTML 대상 거절과 기존 일반 텍스트를 함께 검사한다. 스타일, RTF, 특수 story 및 개체에 대한 제품 지원 범위는 그대로다.

```powershell
& ./build/g119-final/build.ps1
& ./build/g119-final/editor.exe html_clipboard 'clipboard::tests::' native_paste_rejection_preserves native_reverse_body_span_paste --test-threads=1 --nocapture
& ./build/g119-final/build.ps1 wrapper
& ./build/g119-final/wrapper.exe inline_paste_rolls_back_text_and_bold_after_late_verification_failure body_paste_rolls_back_late_validation_failure_in_both_save_formats --test-threads=1 --nocapture
```

고정 엔진 `2d33cc40da36477e` 256패치, Windows GNU Rust 1.93.1과 기존 오프라인 캐시를 사용한다. 하니스는 물리 키, 사용자 클립보드와 외부 앱을 사용하지 않는다. 실제 외부 앱 간 CF_HTML 전달에는 별도의 클립보드를 갖는 허용된 Windows 스테이션이 필요하다. 이전 시도에서 `CreateWindowStationW`가 `0x80070005`를 반환했다.

최종 실행은 앱 표적 13건과 래퍼 표적 2건 모두 통과했다. 앱 로그는 `build/g119-final/win32.log`, 래퍼 로그는 `build/g119-final/wrapper.log`에 있다. 래퍼의 합성 늦은 실패에서는 텍스트·굵기 적용 이후 두 저장 형식의 바이트와 글자 모양 리소스 수가 복원됐다.
