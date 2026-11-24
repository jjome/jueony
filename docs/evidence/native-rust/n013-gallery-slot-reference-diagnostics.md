# N013 기관 프로필 번호 선언의 참조 진단

기준 `47baa048922e73b448acf3af8d35a5b032a16133`. 기관 프로필 미리보기에서 각 번호 선언의 대상 이름을 NFC로 현재 문서의 문단 스타일 목록과 프로필 정의에 대조한다. 유일한 문서 ID를 표시하고, 대상 누락, 이름 모호, 글자 스타일 참조, 선택 문단과 다른 ID를 진단한다. 선택 문단이 같은 ID이면 기본 서식 차이, 글꼴 참조 확인 불가, 기본 서식·글꼴 확인을 구별한다.

기본 서식과 글꼴을 확인해도 전체 저장 정의의 동일성은 미확인이다. 사용자 선택이나 기존 배정 확인창을 기관 미리보기에서 열지 않는다. 연결하려면 어떤 패키지 항목인지, 해당 전체 정의와 현재 문서의 리소스·다음 스타일 참조가 일치하는지 확인하는 포트가 먼저 필요하다. 이후에도 사용자가 명시적으로 고른 슬롯·ID와 원본 지문, 현재 문서·업무·프로필 저장본을 확인 직전에 다시 검사해야 한다.

공식 255패치 엔진 `14adbbf83c779371`의 이름·해시와 기존 아카이브 SHA-256 `134756000c1ad029202bda237416abede0025e98d150a9f7b3892f48ee07fd8f`를 대조한다. Windows GNU Rust 1.93.1에서 기존 캐시로 래퍼·앱·하니스만 순차 링크한다. 데스크톱 권한과 폐기용 TEMP·TMP·APPDATA·LOCALAPPDATA를 사용한다.

```powershell
& ./build/n013-gallery-slot-diagnostics/build-targeted.ps1
& ./build/n013-gallery-slot-diagnostics/harness.exe n013_native_gallery_preview_is_read_only --nocapture --test-threads=1
```

표적은 합성 HWP·HWPX 각각에서 번호 선언의 기본 항목 및 글꼴 일치, 같은 이름의 기본 속성 차이, 글꼴 확인 불가와 읽기 전용 창을 검사한다. 문서 버전·바이트, 업무 스냅샷, 현재 업무 Ctrl+2 및 같은 파일을 사용하는 다른 업무 Ctrl+5 설정을 대조한다.

`n013_native --nocapture --test-threads=1`의 3건이 통과했다. 새 Win32 진단은 양형식에서 실행됐고, 기존 번호 배정 재실행·Undo 회귀도 양형식에서 통과했다. 로그는 `build/n013-gallery-slot-diagnostics`의 `engine.log`, `build.log`, `win32.log`에 있다.
