# NR-19 G129 DOCX 단일 수준 시작값 재정의

기준 9f69a50710e80da35cf0862b1589d46a72a50e0e. 기존 한 문단·두 연속 문단 십진 번호 경계를 사용한다. 인스턴스가 동일한 명시 양수 numId와 레벨 0에 대응하며, 단일 lvlOverride의 수준이 0이고 내용이 startOverride 하나일 때에만 유효한 시작값을 번호 계산에 적용한다. 기존 기본 정의, 형식, 관계, 양수 및 마지막 번호 범위를 유지한다. 다른 수준, 복수 재정의, 전체 수준 교체, 종료값 범위 초과, 다른 ID 및 혼합 깊이는 기존 번호 손실 고지로 돌아간다.

합성 소형 Windows 시험에서 후보 docx_copy.rs의 Reviewed::load와 save 및 실제 HWPX 편집기 재열기를 거쳤다. 기본 시작 7의 한·두 문단은 기존대로, 유효한 시작 재정의 9는 각각 9. Item Alpha 또는 9. Item Alpha / 10. Item Beta였다. 첫 번호와 일반 텍스트 보존 고지를 검토에서 확인했다. 잘못된 경우 검토에서 null과 번호 누락 고지를 확인하고 번호 없는 원래 문단 순서를 읽었다. 전체 사례에서 잘못된 승인 해시는 대상을 만들지 않았고, 승인 저장 후 기존 대상은 TargetExists로 거절됐다. DOCX 원본과 최초 HWPX 바이트는 유지됐다.

build/g129-start-override-9f69/roundtrip.rs를 기존 Windows GNU 앱 캐시와 1잡으로 링크했다. 캐시 호환용 표 삽입 심은 이 평문 표적에서 호출되면 패닉하며 실제로 호출되지 않았다. roundtrip.exe --test-threads=1 --nocapture 두 표적 통과. test.log SHA-256 cea1ad8db010044d776b273753d5277b66dd81aec66ec8fe111d892d290bd59c. 이 실행은 새 정규 257패치 CLI 결과가 아니다. 정규 전체 앱 링크, GUI, 설치, 사용자 자료 및 네트워크 사용은 미실행이다.
