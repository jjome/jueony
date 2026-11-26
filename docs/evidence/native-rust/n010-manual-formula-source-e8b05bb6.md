# NR-12 N010 수동 수식 채우기 원본 확인

기준 `e8b05bb6b1cbbaa9e6db65c7c6cbb8b17e425e3e`. migration N010 및 기존 점 날짜의 윤일·월말·일/월/년, 수식의 상대·절대 참조, Agent 지연 보호와 승인 근거를 대조했다. 날짜 표기와 달력 계산, 수식 문법과 표시 기본값은 그대로다. 현대 한글의 정확한 표시·동작 비교는 설치 환경이 필요하다.

수동 수식 채우기는 미리보기와 승인 때 선택·리비전을 대조했지만, 승인 직전 동일 경로에 다른 파일이 들어오거나 원본을 읽을 수 없게 되는 경우에는 디스크 원본을 다시 확인하지 않았다. 메뉴가 시작할 때 기존 파일 포트에서 경로·지문을 캡처하고 편집 직전에 다시 읽도록 했다. 동일 바이트로 교체한 파일도 기존 파일 포트의 파일 ID 검사를 통과해야 한다. 보호된 탭과 변경된 활성 탭을 승인 경계에서 거절하고, 무파일 문서의 기존 편집은 허용한다.

기존 `window::window_table_calculation::tests::native_formula_fill_menu_opens_and_saves_both_formats`에 미리보기 뒤 공유 잠금과 동일 바이트 파일 교체를 주입하는 HWP·HWPX 사례를 추가했다. 거절 안내, 리비전·결과·Undo·원본 바이트 불변을 검사한다. 같은 표적에는 기존 취소, 정상 적용, 저장·재열기 및 Undo/Redo가 있다. #17과의 링크 경합을 피하기 위해 이 변경의 앱 컴파일 및 HWND 실행은 보류했다.

공식 257패치 `ccf528d99a449241`의 18차 읽기 전용 rlib로 Windows GNU 1.93.1에서 두 소형 래퍼 시험기만 링크했다. 기준과 18차의 날짜·수식·공용 채우기 래퍼 소스 및 엔진 패치가 일치한다. 실제 실행은 기존 래퍼 기능의 회귀이며 위 창 경계 검증은 별도다.

```powershell
$qa = 'build/n010-fill-e8b05bb6'
foreach ($test in @('table_dates','table_formula_fill')) {
    pwsh -NoProfile -File "$qa/check.ps1" -Link -Test $test
    & "$qa/$test.exe" --test-threads=1
}
```

날짜 3건과 수식 1건, 각각 종료 코드 0. 날짜 증분·해석 불가 및 초과 입력·후반 병합 셀 롤백, 양형식 수식 참조와 저장 필드를 확인했다. `build/n010-fill-e8b05bb6/tests.log` SHA-256 `a7af48ffb694afbe2da0a81ffd9e4473d3c3151d9f7344f2202c1e2bcb31ad38`.
