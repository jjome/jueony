# A011 현재 구역 개요 수준 적용과 해제

기준 `f23ddfe0d38599a3dad459c745d29708feb705ac`. 기존 수동 **문단 개요 수준** 메뉴와 `set_body_paragraph_outline`을 사용한다. 엔진이 현재 구역에서 확인한 저장 개요 정의와 수준을 사용하며 새 정의를 만들지 않는다. 일반 사용자 문단 번호는 기존 거절 경계에 둔다.

합성 HWP·HWPX 첫 구역에는 본문 문단과 사용자 번호 문단을, 두 번째 구역에는 별도 문단 스타일을 둔다. 수동 메뉴로 한 수준을 적용하고 해제한 뒤 각 단계의 저장·재열기와 Undo·Redo를 검사한다. 본문, 기존 스타일·정렬, 구역 개요 정의 ID, 이웃 번호, 다른 구역의 본문·스타일·개요가 유지되는지 대조한다. 취소·범위 밖 수준·팝업 중 선택 변경과 API의 오래된 버전을 거절한다. 래퍼 표적은 보호된 배포 문서와 개요 정의가 없는 합성 입력의 거절을 검사한다.

공식 255패치 `14adbbf83c779371`의 기존 캐시를 사용한다. Windows GNU Rust 1.93.1에서 표적만 순차 링크하며 링크 시작 전 2 GiB 여유 메모리를 확인한다. 테스트 데스크톱 권한과 폐기용 TEMP·TMP·APPDATA·LOCALAPPDATA를 사용한다.

```powershell
& ./build/a011-section-outline/build-targeted.ps1
& ./build/a011-section-outline/harness.exe native_paragraph_outline_uses_saved_section_definition_in_both_formats --nocapture --test-threads=1
& ./build/a011-section-outline/wrapper-targeted.ps1
```

실제 한글 2024와 Agent 경로는 미실행이다. 제품 로직은 변경하지 않았다.

Win32 수동 메뉴 1건과 래퍼 1건 통과. 둘 다 HWP·HWPX를 검사했다. 링크 전 메모리는 각각 2,396,188 KiB와 3,907,776 KiB였다. `build/a011-section-outline` 아래 `win32.log`, `wrapper.log`, `memory.log`에 결과를 남겼다.
