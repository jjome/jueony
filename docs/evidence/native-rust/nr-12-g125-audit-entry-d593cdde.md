# NR-12 G125 정규 GUI와 CLI의 둘째 쪽 셀 넘침

검증 기준 `d593cddefb7baad77d02861188c058af5426d529`. 실행 파일은 `27e4b1bc395f93d413b954927884db9b7e19ce8e`의 기존 정규 오프라인 키트와 256패치 엔진 `2d33cc40da36477e`를 사용했다. CLI와 감사 모달 파일은 두 기준 사이에 차이가 없었고 감사·쪽 이동 명령 경로와 생산 감사 로직도 동일했다. 새 링크는 실행하지 않았다.

`a048-exact-split.hwpx`에서 한 쪽에 가로 병합 표 하나가 있도록 두 쪽 합성 HWPX를 만들어 둘째 쪽 표만 1,200 HWPUNIT으로 좁혔다. 정규 CLI로 합성 HWP 사본을 준비했다. 양형식에서 이후 GUI와 CLI는 같은 파일을 열었으며 검사 중 파일 저장을 호출하지 않았다.

- **CLI** `audit <source> 1`에서 0건, `2`와 `1-2`에서 각각 같은 경고 1건이었다. 경고는 2쪽, 표 주소 구역 0·본문 문단 1·컨트롤 0, 모델 셀 0의 행 `0..1`, 열 `0..2`, 셀 문단 0의 문자 `0..1`에 대한 `text_outside_cell`이었다.
- **GUI** 첫째 쪽에서 정규 ‘쪽의 표 셀 검사’를 실행해 경고 창이 열리지 않는 것을 확인했다. ‘다음 쪽’ 후에는 ‘2쪽 · 글줄 넘침 · 1행 1열 · 중첩 0’ 한 줄이 나왔다. 실제 Win32 ‘이동’ 버튼을 눌러 닫고 문서 영역을 캡처했다. 두 형식 모두 세로 캐럿 18픽셀이 클라이언트 좌표 `(357,132)–(358,140)`에 추가됐다. 같은 CLI 글줄 시작점을 창의 페이지 배율로 바꾼 좌표는 `(357.76,132.48)`이다.
- **보존** Undo 명령을 직접 호출한 뒤에도 두 형식의 문서 영역 픽셀은 모두 일치했고 상태 영역만 바뀌었다. Undo 메뉴 표시도 전후 동일했다. GUI는 저장 확인창 없이 종료 코드 0으로 닫혔다. 사전·사후 입력 SHA-256이 일치했다. GUI 검사는 Codex 샌드박스의 폐기 Known Folder에서 실행했다.

격리 작업트리의 `build/rhwp-wrap/nr12-g125-entry`에 합성 준비 `new-fixture.ps1`, HWND 조작 `gui.ps1`, 픽셀 대조 `pixels.ps1`, JSON 6개와 로그가 있다. 기존 키트의 GUI SHA-256은 `4c0514656cd0c8553c247e59e518e722df84d56cf21a722caf47ef0da52ab670`, CLI는 `7b58e919b88faee1f86e49c5b2fb5e54035ee18a904715b4e0a2c4430d1b0e72`다.

```powershell
$d = 'build/rhwp-wrap/nr12-g125-entry'
& "$d/new-fixture.ps1" "$d/two-page.hwpx"
& "$bin/jueony-doc.exe" convert "$d/two-page.hwpx" "$d/two-page.hwp"
foreach ($ext in 'hwpx','hwp') {
    foreach ($page in '1','2','1-2') {
        & "$bin/jueony-doc.exe" audit "$d/two-page.$ext" $page |
            Set-Content "$d/two-page.$ext-$page.json"
    }
}
& "$d/gui.ps1"
& "$d/pixels.ps1"
```

실행 로그 SHA-256은 `gui.log`가 `203a73364b7fc627f641d8b13523143dacb34aae138c248d56c174e2da3f5aee`, `pixels.log`가 `9b1e09a30e92c4c1cb2114edde66c6ab5a354240ec125e20b77219bab31a7670`이다. 이번 범위는 합성 가로 병합 표다. 일반 비병합·비중첩 셀의 내부 넘침과 외부 기관 문서는 포함하지 않았다.
