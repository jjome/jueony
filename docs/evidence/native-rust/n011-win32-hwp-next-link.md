# N011 HWP 다음 스타일 연결의 일반 Win32 메뉴 검증

기준 `24074cf9477eed33a3b8a0b8c3dfc401b25eedb1`. 제품 메뉴와 키 매핑은 기존 그대로 사용한다. 합성 HWP 원본에서 빠른 선택 목록에 노출되는 문단 스타일 `본문`의 다음 링크를 합성 B에 연결한다. 대상 HWP·HWPX에는 먼저 다른 선언 하나를 넣어 대상 B의 ID를 원본 B와 다르게 만든다. 대상 B는 같은 저장 정의 또는 같은 이름의 다른 저장 정의를 사용한다.

기존 **문단 스타일 가져오기** 메뉴에서 HWP 원본 경로, 원본 스타일, 새 이름을 입력한다. 일치 사례는 리비전 한 건, 저장·재열기 후 새 A→기존 B와 기존 B의 자기 참조 및 본문 스타일 ID, Undo 한 번에 원래 목록으로 복귀함을 검사한다. 다른 정의 사례는 리소스 확인 실패와 리비전 불변, 재열기에서 기존 목록·링크만 유지됨을 검사한다. 마지막으로 양쪽 원본의 바이트를 대조한다.

```powershell
& ./build/n011-win32-next-link/build-targeted.ps1
& ./build/n011-win32-next-link/harness.exe n011_hwp_next_style_import_win32_roundtrip_and_reject --nocapture --test-threads=1
```

공식 255패치 `14adbbf83c779371` 입력과 기존 엔진 아카이브 SHA-256 `134756000c1ad029202bda237416abede0025e98d150a9f7b3892f48ee07fd8f`를 사용한다. 새 링크는 여유 물리 메모리 2 GiB 이상에서 시작한다. 합성 자료와 폐기용 TEMP·TMP·APPDATA·LOCALAPPDATA만 사용하며 한글 2024는 실행하지 않는다.

Win32 표적 1건 통과. HWP·HWPX 각각에서 일치·거절을 실행했다. 첫 실행의 시험은 글자 스타일을 제외한 목록 길이를 새 ID로 취급해 단언에 실패했다. 대상 B 바로 뒤에 새 정의가 추가되는 고정 입력의 실제 ID를 사용해 수정했다. 최초 링크는 2,675,092 KiB, 재링크는 2,466,928 KiB에서 시작했다. `build/n011-win32-next-link`에 `memory.log`, `initial-assertion.log`, `relink.log`, 최종 `win32.log`를 남겼다.
