# A011 정규 AI 구역 개요 제안

기준 `d593cddefb7baad77d02861188c058af5426d529`. 내부 승인 선행 범위를 반영해 OpenAI 문단 개요 수준 제안을 메뉴 ID 1657에 연결했다. 1653–1656과 일반 문단 번호 명령은 그대로다. 현재 구역의 고정 정의에서 지원하는 한 수준 또는 해제를 사용자가 로컬로 고른다.

전송 확인 앞뒤에 문서, 업무, 캐럿, 리비전과 원본을 대조한다. 요청은 고정 지시와 도구의 슬롯 0 계약을 사용한다. 문서 본문·경로·업무·스타일·정의 ID와 현재/목표 수준은 로컬 승인 객체에 둔다. 편집은 응답 이후 별도 확인을 거친다. 승인 시 범위와 같은 형식 사본 재열기를 다시 검증한다.

합성 HWP·HWPX에 현재 구역과 이웃 구역 스타일을 준비한다. 실제 Win32 메뉴에서 전송 거절, 편집 거절, 적용과 해제를 구동한다. 루프백 요청의 고정 지시와 슬롯 스키마를 확인하고, 적용·해제 후 저장·재열기와 Undo에서 정의 ID·수준·원문·다른 구역 스타일을 대조한다.

```powershell
& ./build/a011-outline-menu/build-targeted.ps1
& ./build/a011-outline-menu/harness.exe native_openai_a011_outline_release_menu --ignored --nocapture --test-threads=1
```

공식 256패치 `2d33cc40da36477e`의 기존 캐시와 Windows GNU Rust 1.93.1을 사용한다. 링크 시작 전 2 GiB 여유 메모리를 확인한다. 폐기용 환경에서 합성 키와 localhost WinHTTP만 사용한다.

Win32 루프백 표적 1건과 메뉴 ID 및 기존 일반 문단 번호 회귀 각 1건이 통과했다. 링크 전 메모리 기록은 `free_kib=6776424`다. `build/a011-outline-menu`에 `win32.log`, `menu.log`, `numbering.log`, `memory.log`가 있다. 실제 계정·외부 요청은 사용하지 않았다.
