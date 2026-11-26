# NR-21 N029 A005 병합 구조 비교

기준 `456e0ff63f6370e1b78bf8cc48c7e26b59462978`. 기존 A005는 병합 후 비교에 네 문단의 보존만 설명했다. 실제 사본 레이아웃이 검증한 구조는 선택한 2×2의 개별 셀 네 개가 1행 1열을 시작점으로 하는 병합 셀 한 개로 바뀐다는 것이다. 양쪽 패널에 같은 쪽·구역·앵커 문단과 행열 범위를 표시하고, 전에는 개별 셀 수, 후에는 병합된 셀 수와 차지하는 범위를 표시한다. 변경 항목은 한 개다. 기존 대상 검증과 동일 형식 사본 검증이 이미 네 셀, 병합의 위치·범위, 문단 순서와 범위 밖 페이지 레이아웃의 보존을 확인한다.

기존 GUI 없는 A005 독립 표적에서 HWP/HWPX의 정확한 전후 문자열과 변경 항목 수를 검사했다. 병합된 실제 셀의 소유 위치와 가시 문단 순서, 이웃 본문의 보존, 잘못된 탭에서 원본 바이트 보존, 한 번 Undo 뒤 바이트 일치를 확인했다. 이웃 본문과 내부 레이아웃·직렬화 덤프는 전후 요약에 나오지 않는다.

Windows GNU Rust 1.93.1과 준비 엔진 `2d33cc40da36477e` 256패치 캐시를 재사용했다. 현재 래퍼·편집기 라이브러리, R10 메타데이터와 GUI 없는 R10 실행 파일 준비 및 아래 표적이 종료 코드 0이었다. Windows 모달과 전체 GUI는 미실행이다.

```powershell
pwsh -File build/n029-structure/check.ps1
& build/n029-structure/n029-r10.exe --exact agent_review::agent_rectangle_merge::tests::a005_internal_rectangle_review_keeps_order_and_rejects_changed_tab --nocapture --test-threads=1
```

스크립트는 기존 `release-888b4e2b` 의존성 캐시를 읽고, 출력과 폐기용 TEMP·APPDATA를 이 작업트리의 `build/n029-structure`에 둔다.

원시 실행 로그 SHA-256은 CBA918D622AE6813F720CF5D4A324C287E9283D20F1BE610301929D0C24B906B 이다.
