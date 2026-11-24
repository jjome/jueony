# NR-10 G119 제한된 Windows HTML 붙여넣기

기준은 `3b8ae906`이다. Ctrl+V와 붙여넣기 메뉴가 같은 경로를 사용한다. 한 번 연 Windows 클립보드에서 등록 형식 `HTML Format`을 우선 확인한다. 해당 형식이 없으면 기존 `CF_UNICODETEXT`를 사용한다. HTML이 있는데 데이터나 대상이 지원 범위 밖이면 원문을 보존하고 안내한다. 그 경우 일반 텍스트로 자동 대체하지 않는다.

HTML은 256 KiB 이하의 UTF-8만 받고 CF_HTML 헤더의 HTML/조각 시작·끝 바이트와 조각 주석을 확인한다. 외곽의 HTML은 조각 위치 확인에만 사용한다. 조각은 단일 인라인 흐름 또는 속성 없는 단일 `p`·`div`를 지원한다. 텍스트, `b`·`strong`, 속성 없는 `span` 및 링크의 글자 내용을 읽는다. 링크 주소, `SourceURL`, 파싱 가능한 `script`·`style`·`img`·`link` 노드는 버린다. XML 파서에 DTD/엔터티 리졸버 및 네트워크 기능을 연결하지 않는다. CSS, 표·목록·여러 문단, 스타일 선언, 복구 파싱이 필요한 일반 HTML, RTF 서식은 지원 범위 밖이다.

지원 대상은 일반 본문의 한 문단과 UTF-8 경계가 유효한 현재 선택 또는 캐럿이다. 표 셀과 문단을 넘는 선택은 HTML의 적용 대상에서 제외한다. 기존 Unicode 붙여넣기를 사용하면 텍스트의 표 셀 및 여러 문단 경로는 유지된다. 문서 버전과 범위를 편집 전에 확인한다. 본문 텍스트와 일반·굵은 글자 모양을 한 엔진 스냅샷에서 적용하고, 결과 문자열과 적용 범위 밖 글자 모양을 검증한 뒤 Undo를 한 번 기록한다. 늦은 검증 실패 시 엔진 스냅샷을 복원한다. 별도 삽입 전 미리보기 모달은 이 범위에 포함하지 않았다.

## 격리 Windows 재현

GNU Rust 1.93.1, 검증된 준비 엔진 `51a97fdb577378f1` 및 기존 오프라인 캐시를 사용했다. 준비 매니페스트의 패치 254개와 기준의 해시가 일치했다. 출력과 임시 프로필은 `build/rhwp-wrap/g119-html`이다. `build.ps1`과 `run-wrapper.ps1`이 사용한 컴파일 옵션을 기록한다.

```powershell
editor.exe html_clipboard 'clipboard::tests::' native_paste_rejection_preserves native_reverse_body_span_paste --test-threads=1 --nocapture
wrapper.exe inline_paste_rolls_back_text_and_bold_after_late_verification_failure body_paste_rolls_back_late_validation_failure_in_both_save_formats --test-threads=1 --nocapture
git diff --check
```

- `win32.log` 12건 통과. 격리 창의 합성 Ctrl+V에 원시 CF_HTML 바이트를 전달했다. HWP/HWPX에서 한글과 보조 평면 문자의 역방향 선택을 대체하고, 외부 리소스 없이 의도한 구간만 굵게 표시되는 것을 저장·재열기로 확인했다. 한 단계 Undo/Redo, 잘못된 범위·버전, 잘린·복합·과대 입력, 표 셀·여러 문단 선택 거절에서 커서·선택·버전·원본 바이트 보존을 확인했다. 기존 일반 텍스트 경로도 통과했다.
- `wrapper.log` 2건 통과. 텍스트 삽입·굵기 적용 후 의도한 검증 실패에 대해 글자 모양 리소스 수와 두 형식의 저장 바이트가 복원됐다. 기존 일반 텍스트 붙여넣기 롤백도 통과했다.
- `build-final.log` 빌드 성공. `git diff --check` 통과.

외부 앱의 실제 클립보드와 물리 입력은 미실행이다. 기존 독립 스테이션 생성이 `CreateWindowStationW: 0x80070005 (ACCESS_DENIED)`로 실패했다. 재검증하려면 독립 클립보드가 허용된 Windows 스테이션과 실제 HTML을 내보내는 앱이 필요하다. 현재 사용자의 클립보드·프로필·입력 데스크톱은 검증에 사용하지 않았다.
