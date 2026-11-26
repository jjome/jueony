# NR-19 G129 같은 목록의 연속 두 십진 번호

기준 d816a36641027714b542f229b86307bb31260c57. 기존 단일 문단 계약을 유지하고 DOCX 본문 전체가 인접한 비어 있지 않은 두 평문 문단인 경우만 추가한다. 모두 동일한 양수 numId와 명시 레벨 0이어야 한다. 기존의 단일 정의와 단일 인스턴스, 번호 관계·콘텐츠 유형·시작값·decimal·공백 suffix·%1. 검사도 통과해야 한다. 마지막 번호는 i32의 양수 범위여야 한다. 별개 ID, 혼합 깊이, startOverride, 다른 본문 블록과 세 번째 문단은 상세 손실 고지로 돌아간다. JSON의 preserved_decimal_prefix는 기존과 같이 첫 번호를 반환한다. 검토의 상세 고지는 두 번호를 적고 목록 구조가 빠진다고 밝힌다.

Windows 소형 하네스에서 실제 Reviewed::load와 save, HWPX 쓰기·재열기를 실행했다. 단일 번호, 단일 덮어쓰기, 정상 인접 두 문단, 두 문단 덮어쓰기, 별개 ID, 혼합 깊이를 합성했다. 정상 두 문단은 각각 7. Item Alpha와 8. Item Beta였다. 벗어난 경우 번호를 쓰지 않고 기존 상세 고지를 반환했다. 잘못된 DOCX 승인 해시는 파일을 만들지 않았으며 원본 바이트를 보존했다. 승인 저장 후 재시도는 TargetExists로 거절했고 최초 HWPX 바이트가 유지됐다.

build/g129-two-decimal-d816/roundtrip.rs에 실제 후보 코드와 기존 캐시를 연결한 하네스가 있다. 실행은 roundtrip.exe --test-threads=1 --nocapture. rustc Windows GNU 기존 캐시 1잡 링크에서 두 표적 통과. test.log SHA-256 26a9cda1afba9977e5591c409d6e032c59c8c54b7068f2c7b5a065c589f2b3f0. 기존 앱 rlib의 버전 차이로 호출되지 않는 표 삽입 포트에 검수용 심을 사용했다. 이 실행은 257패치 정규 앱 링크 또는 정식 CLI의 결과가 아니다. GUI, 새 전체 링크, main과 원격 변경은 미실행이다.
