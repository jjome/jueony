# NR-05 / NR-12 A007 표 쪽 나눔 단독 편집

기준은 `a5accd6818c1192a895b07d2a7edf018080821b1`이다. 기존 공개 `set_table_pagination`은 쪽 나눔과 제목 행 설정 전체를 받는다. 새 공개 `Document::set_table_page_break`는 편집 시점의 제목 행 수와 반복 설정을 읽어 유지하며, 기존 원자 편집과 평면 표·보존 검사를 사용한다.

Windows GNU의 준비 엔진 `2d33cc40da36477e`를 사용한다. 준비 매니페스트의 원본 커밋과 패치 256개 이름·SHA-256 및 두 준비 스크립트 해시로 소스 ID를 다시 계산해 확인했다. 빌드 출력과 검증 프로필은 지정 작업트리의 무시 경로에 둔다.

```powershell
cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a007-page-break/target --test table_pagination
```

표적은 HWP/HWPX에서 쪽 나눔 세 모드 저장·재열기, 제목 행과 반복·셀 내용 유지, 이미 설정된 값의 무변경 인코딩, 병합 표 거절 시 편집 전후 인코딩 바이트 일치를 대조한다. 쪽 경계 회귀는 셀 단위에서 행 단위로 바꾼 뒤 이어지는 쪽의 제목 행 두 개와 앞뒤 본문 행 배치를 확인한다.

이 작업 범위는 공개 래퍼까지다. 기존 앱 메뉴와 Agent 경로, 전체 앱 링크, 한컴 비교는 별도 검증 범위다.

Windows GNU 표적 테스트 5/5 통과, 종료 0. 로그 경로는 build/rhwp-wrap/a007-page-break/table-pagination.log, SHA-256은 694eb575c46cc97af828f109d2565554607da17e019ed6148cba7853cb1156b7이다.
