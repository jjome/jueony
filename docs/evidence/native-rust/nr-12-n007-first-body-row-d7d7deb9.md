# N007 반복 제목과 첫 본문 행의 경계

기준 `d7d7deb924feb9f8cce30c34ee01d4c56969a975`, 전용 브랜치 `codex/nr12-n007-header-row-d7d7deb9`. 정식 준비 엔진 `14adbbf83c779371`의 패치 255개 및 파일 2,117개를 `Test-NativePreparedEngine.ps1`로 재검증했다.

기존 G098 행 삽입의 원자 편집, 페이지 격자 확인, 구조 및 리소스 대조를 재사용한다. 추가 지원은 한 쪽에 완전히 렌더되는 평면 표의 연속 반복 제목과 첫 본문 행 사이로 제한된다. 표의 행 단위 나눔 설정과 기존 제목 플래그를 보존하고, 첫 본문 행을 본떠 빈 비제목 행 하나를 추가한다. 기존 제목·본문 셀의 구조 및 내용은 행 이동을 제외하고 동일해야 한다. 캡션·보호·지원 외 병합과 다른 삽입 위치는 거절한다.

내부 Agent 경계는 편집기·문서 버전·쪽·셀·형식·연결 파일을 검증한다. 같은 형식 사본에서 실제 삽입과 저장·재열기를 확인한 후 제안을 만들고, 단일 typed 호출을 명시적으로 승인한 뒤 원본 편집 버퍼에 한 변경을 기록한다. 공급자·메뉴 연결은 이번 검증 범위 밖이다.

## 검증

- `table_pagination` 3건 통과. 합성 4×2 HWP/HWPX 모두 제목 2행이 유지됐고 첫 본문 앞 삽입 후 5×2, 빈 비제목 행, 기존 셀 값과 같은 형식 재열기를 확인했다. 경계 밖 삽입은 양형식의 열린 문서 인코딩을 변경하지 않았다.
- `table_rows::tests` 9건 통과. 제목과 본문 사이로 들어가는 세로 span을 실제로 가진 두 형식에서 삽입이 차단됐고, 거절 전후 재인코딩 바이트가 일치했다. 기존 G098 행 편집 및 양식도 통과했다.
- 내부 Agent 표적 1건에서 HWP/HWPX 각각 같은 형식 승인 사본, 취소, 빈 배치·형식·선택·이전 버전 거절, 한 번 Undo/Redo, 10개 비병합 셀, 제목 분류, 한글·이모지, 같은 형식 파일 재열기 및 원본 파일 바이트를 확인했다.

```powershell
./scripts/Test-NativePreparedEngine.ps1 -PreparedEngine build/rhwp-wrap/pinned-rhwp -ReferenceEngine build/rhwp-engine/source-14adbbf83c779371
$o = 'build/rhwp-wrap/nr12-n007'
& "$o/run-wrapper.ps1"
& "$o/run-wrapper-unit.ps1"
& "$o/run-isolated-agent.ps1"
```

전체 앱 테스트 바이너리 컴파일은 기준 자체의 메뉴 ID 중복에서 중단됐다. `document_menu.rs`의 `UserStyleShortcuts`와 `ReadSelection`에 모두 `1637`이 지정돼 Rust `E0081`이 발생했다. 해당 공용 파일은 수정하지 않았다. 격리 하니스는 실제 `agent_review.rs`와 에디터 라이브러리를 링크하고, 관련 없는 기존 검토 코드가 참조하는 `preview::validate_page` 본문만 그대로 가져왔다. 전체 앱 실행과 외부 공급자 검사는 수행하지 않았다.
