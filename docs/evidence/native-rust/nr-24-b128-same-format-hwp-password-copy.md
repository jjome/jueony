# NR-24 B128 · 같은 형식 HWP 암호 사본

기준 9a171babde46274d5f78b165efc52775dd0b3a89. 메뉴 1851의 위치 선택기는 원본이 HWP면 HWP만, HWPX면 HWPX만 제시한다. 파일 포트도 원본 바인딩과 목적지 형식을 일치시킨다. HWP는 고정 엔진의 export_hwp_with_adapter_snapshot_with_password_and_report를 사용해 손실이 보고되면 결과를 반환하지 않는다. 암호 재열기에 성공하며 일반 열기로는 보호 문서로 판별되는 바이트만 게시한다. 기존 HWPX API와 암호 없는 일반 열기·저장 경로를 유지한다. 원본 검증 핸들, no-clobber, readback, 두 암호 확인과 편집·복구 상태 경계를 재사용한다.

Windows GNU 1.93.1, 기존 오프라인 엔진 및 의존성 캐시를 읽기 전용으로 사용했다. 새 정규 앱이나 Win32 시험 실행 파일은 링크하지 않았다.

- wrapper.ps1 · 래퍼 1건 통과. HWP/HWPX 올바른 암호의 한글·보충 평면 문자와 2×3 표의 소유·셀 수, 틀린 암호·빈 암호·일반 열기의 거절. 로그 SHA-256 65e0dea8290bc209e4092e0a97325565baecd1537f375ee714d1e7f20b0985c2.
- file-flow.ps1 · 네이티브 파일 흐름 2건 통과(0.71초). 두 형식의 확인 불일치·다른 대상 확장자·기존 대상·원본 외부 변경 거절 및 원본 바이트·바인딩 보존, Undo 뒤 원래 경로 저장. 로그 SHA-256 8e9be4f1528ce46feb639de91fe8a70378a14c4a2507cf551d05503387d9d2c3.
- type.ps1 -Metadata · 래퍼, 라이브러리, Win32 시험 구성 및 native_file_flow 메타데이터 검사 종료 0. 로그 SHA-256 3c4711dd1939aa09f9460cf03b8c02e8cedeefe4fe10b3dc2996f655e6401ad0.

명령과 원시 로그는 build/b128-hwp에 있다. 실제 메뉴·Shell 대화상자, 정규 설치, 다른 편집기 호환 및 R05 평문 복구 수명은 이 실행 범위에 포함하지 않았다.
