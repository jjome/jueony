# NR-25 휴대용 GUI 프로필 사전 검사

기존 휴대 키트 실행 전 조건을 확인하는 [읽기 전용 검사](../../../scripts/Test-NativeEditorGuiProfile.ps1)를 추가했다. 현재 프로세스 토큰의 LocalAppData 경계, 그 아래 Jueony 항목의 존재, 상속된 기관 정책 변수 여부를 확인한다. 실패 코드는 실제 경로와 프로필 내용을 포함하지 않는다.

PowerShell 7에서 구문 검사를 통과했다. 현재 검사 프로세스의 기본 호출은 종료 0이었다. 범위 밖 루트를 지정하면 `KNOWN_FOLDER_OUTSIDE_DISPOSABLE_ROOT`, 합성 기관 정책을 상속하면 `INSTITUTION_POLICY_INHERITED`로 각각 종료 1이었다. Jueony 항목이 이미 있는 분기는 소스를 확인했다.

이 기록은 프로필 사전 검사 결과다. [8a5090aef 휴대 키트](nr-25-8a5090aef-windows-kit.md)가 중단된 당시 프로세스 토큰의 원인은 미확정이며, 휴대 키트의 GUI 재실행 검증이 남았다.
