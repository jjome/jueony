# NR-21/NR-24 양형식 메모리 편집 실행 검증

대상 제품 후보 1462a622ef3e624ef8daadb39f3f6ad49eea61cd. 공식 256패치 엔진 2d33cc40da36477e와 기존 Windows 캐시를 사용했다. 앱 바이너리 대신 Jueony 라이브러리와 신규 독립 통합 시험을 링크했다. `edit-policy-direct.exe --exact workspace_body_edit_undo_and_approved_macro_in_both_formats --nocapture --test-threads=1` 통과. HWP/HWPX 각각 활성 B에서 A의 기존 본문 편집·Undo·준비 후 도착한 잠금의 승인 매크로 거절, 원본 바이트 보존, B 및 업무 밖 파일의 정상 편집·Undo, A 잠금 해제 후 Undo·승인 매크로 적용을 확인했다. 일반 오프라인 Cargo check --bin도 종료 코드 0으로 완료됐다.

파일에 바인딩된 편집 트랜잭션은 WorkspaceStore::open을 호출해 매번 현재 JSON을 조회한다. 연결 루트가 없으면 경로 정규화와 조상 핸들 열기 전에 반환한다. 연결 루트가 있는 프로필의 업무 밖 파일은 대상 canonicalize와 루트 비교를 거치지만 정책 파일이나 조상 핸들을 별도로 열지 않는다. 규칙이 적용되는 루트 안의 일반 파일도 준비 및 적용 검사에서 정책과 실제 대상의 조상을 재확인한다. 이는 소스 경로를 확인한 결과이며 키별 I/O 횟수·지연 시간은 계측하지 않았다.

하니스 스크립트와 결과는 build/nr21-mutation-lock-store의 edit-policy-direct.ps1, edit-policy-direct-build.log, edit-policy-direct-tests.log와 memory-edit-app-check.log에 있다. 전체 Win32 앱 테스트 실행과 UI 입력 지연 실측은 후속이다.
테스트 로그 SHA-256: 57F98768BB725BFBFF230FB57ED97B4CC979165CC41505EBE9AA0ADCDBC23635
