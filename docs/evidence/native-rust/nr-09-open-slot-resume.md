# NR-09 · 저부하 교대 쌍 재개

[50차 결과](nr-09-e2b459cd-portable-open-slot50.md)의 4bde1a73·e2b459cd와 동일한 73쪽 HWP/HWPX를 쓴다. 지표는 프로세스 시작부터 같은 PID의 정확한 문서 제목 HWND까지다. 첫 페인트와 캐럿은 계측 범위 밖이다.

#16·#17의 작업이 끝나고 측정 슬롯을 받은 뒤, 기존 호스트 전체 관측을 약 1초 간격으로 시작한다. JSONL의 각 행에는 UTC와 직전 표본 이후의 CPU `cpu`(%), 컴파일·링크 수 `builders`, 가용 메모리 `freeKiB`가 필요하다. 관측기 시작과 별개로 슬롯 시작 시 다음 공용 출력 경로에 10분 마감 시각을 한 번만 설정한다.

```powershell
$kits = 'build/nr25/nr09-portable-e2b459cd'
$slot = "$kits/opens-resumable-01"
New-Item -ItemType Directory $slot -ErrorAction Stop | Out-Null
[datetime]::UtcNow.AddMinutes(10).ToString('o') | Set-Content "$slot/deadline.utc"
```

같은 출력·호스트 로그에 대해 아래 호출을 한 번에 하나씩, **매 쌍 새 빈 폐기 Known Folder**를 가진 승인된 셸에서 실행한다. 실행기는 다음 형식·쌍 번호를 결정하며, 소비한 프로필 ID를 다시 받지 않는다. 폐기 셸을 발급하는 기존 절차는 별도로 필요하다.

```powershell
$kits = 'build/nr25/nr09-portable-e2b459cd'
$slot = "$kits/opens-resumable-01"
& ./docs/evidence/native-rust/nr-09-open-slot-pair.ps1 -Output $slot `
  -HostLog "$slot/host.jsonl" -OldKit "$kits/4bde1a73" -NewKit "$kits/e2b459cd" `
  -FixtureDirectory build/rhwp-wrap/g127-sparse-c214161a
Get-ChildItem $slot -Filter 'pair-*.json' | ForEach-Object {
    Get-Content $_.FullName -Raw | ConvertFrom-Json
} | Sort-Object index,format | Format-Table format,index,status,observations,reason
```

실행 전 약 5초 이상 호스트 저부하 구간을 확인하고, 기존 실행기는 편집기 시작 전마다 3초 부하 표본을 다시 확인한다. CPU 35% 이하, 2GiB 이상, 컴파일·링크 0개 기준은 유지한다. 한쪽이 부하 가드에 걸리면 남은 실행을 멈추고 관측된 행과 CPU를 보존한다. 다음 호출에서는 새 프로필과 반대 제품 순서를 사용한다. 관측 중 부하 초과는 `invalid`, 사전 창 또는 호스트 표본 누락은 `missing`으로 기록한다. 앱 실행이나 보호 가드에서 예상 밖 오류가 나면 로그를 남기고 슬롯에서 원인을 확인한다.

형식별 번호 0은 첫 시도다. 웜 통계에는 두 관측과 호스트 조건을 통과한 번호 1 이상만 사용한다. 각 형식 유효 웜 5쌍 또는 공통 10분 마감으로 끝내며 마감 55초 전부터 새 쌍을 시작하지 않는다. 프로필 생성과 대기도 마감에 포함한다. 외부 발급 셸의 시간 초과 제어는 기존 슬롯 관리에서 적용한다. OS 파일 캐시는 비우지 않는다.

준비 검사는 두 PowerShell 파일의 파서 오류 0, 기존 실행기의 `-FingerprintsOnly` 통과, `nr-09-open-slot-pair.ps1 -SyntheticScheduling` 통과다. 합성 일정은 첫 HWPX 무효 분리, HWP 웜 무효 후 번호 진행, 형식별 유효 5쌍에서 종료를 확인했다. 폐기 HWND 실행, 실측, 설치는 하지 않았다.
