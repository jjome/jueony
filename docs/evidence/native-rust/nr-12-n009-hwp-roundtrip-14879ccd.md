# N009 기존 HWP 저장 SUM의 왕복 검증 범위

기준은 `14879ccd5e0ec17b715abb6517902611703cfb48`이다. 공개 저장 갱신 서비스의 HWPX 한정 조건은 유지했다.

로컬 HWP 경로 67개를 읽기 전용으로 열었다. 추적 시료 22개, 기존 N041·공개 코퍼스·N016 캐시 44개, 준비 엔진 빈 문서 1개다. 경로 수에는 코퍼스 간 중복과 앱이 생성한 출력이 포함된다. 67개 모두 파싱됐고 필드 쿼리에서 `FieldType::Formula`가 검출되지 않았다. 따라서 실제 기존 HWP의 한 쪽 정순 SUM 필드가 쓰기 및 재열기 과정에서 달라지는지 실측할 적격 원본은 이 목록에 없었다.

별도의 합성 시료에서 엔진 내부 갱신 후 HWP writer로 저장해 다시 열었다. 캐시값은 3에서 21로 바뀌었고 재열기에서 명령 전체와 표시값, 필드 종류, 필드 ID, ctrl ID, 속성 비트, 기타 속성 바이트, instance ID, memo index가 갱신 직후와 일치했다. 기존 표적은 다른 셀, 한 쪽 표 격자, 체크포인트 복원과 HWPX 왕복도 계속 검증한다. 생성 시료의 HWP 속성은 `properties=0`, `extra_properties=8`이었다.

준비 엔진 HWP 파서는 CTRL_HEADER에서 속성·기타 속성·UTF-16 명령·필드 ID를 읽는다. 재작성 시 직렬화기는 이 값으로 CTRL_HEADER를 구성하고, 본문 필드 종료 마커도 ctrl ID와 기타 속성에서 재구성한다. 파서가 읽은 속성의 일치는 실제 원본 레코드 및 종료 마커의 보존과 별개의 조건이다. 차후 적격 공개 HWP가 확보되면 원본과 no-op/갱신 writer 경로의 필드 레코드·마커를 비교하고, 재열기에서 필드 ID·식/형식·속성·표시값·조판을 함께 확인해야 한다. 이 증거가 생기기 전까지 HWP 저장 갱신을 차단한다.

Windows GNU, 공식 255패치 엔진 입력 `14adbbf83c779371` 캐시로 내부 표적 2건 통과. 신규 링크 전 가용 물리 메모리 5,122,832 KiB. 공식 입력 검증 커밋 `04488c73`과 패치 및 준비 스크립트 차이가 없었다.

```powershell
$d = (Resolve-Path 'build/rhwp-wrap/nr12-n009-hwp-roundtrip').Path
$env:JUEONY_N009_HWP_INPUTS = "$d/inputs.txt" # UTF-8, 한 줄에 한 로컬 HWP 경로
& "$d/wrapper-unit.exe" --include-ignored --test-threads=1 --nocapture n009_refresh_stored_sum_witness
```

빌드 하니스는 같은 폴더의 `run.ps1`, 실행 결과는 `probe.log`에 있다. 로그 SHA-256 `4e88fb0045ee0468487a21e3a6fa24e28bdc1fc721cb717f196e16877890e0bc`. 운영 한글, 외부 계정, 전체 릴리스는 이번 범위에서 사용하지 않았다.
