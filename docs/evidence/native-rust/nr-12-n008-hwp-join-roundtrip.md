# NR-12 A049/N008 HWP 다음 표 붙이기

기준 03d36d13. 기존 HWPX 래퍼와 Agent 승인을 보존한다. 수동 경로는 열린 HWP의 같은 구역·한 쪽에 있는 연속 1×2 일반 표 두 개에 한해 기존 HWPX 소유·행/열 호환 검사 및 원시 BodyText 재구성 비교를 통과해야 한다. 구분/뒤 표 호스트의 명시 쪽·단 나눔을 별도로 거절한다. 캡션·폭 불일치·병합·보호 셀은 실패 시 원본 직렬화 값이 유지된다. 중첩 및 기타 복합 표는 기존 일반 격자 조건에서 계속 차단한다.

HWP 편집은 동일 형식으로 내보내고 재열어 내용 손실 보고, 원시 TABLE 레코드 1개와 BodyText 재구성 동치, 앞 표 메타데이터, 네 셀 모델과 너비·높이, 구역 모델·리소스, 1쪽 2×2 격자를 확인한 뒤 트랜잭션을 완료한다. 검증 오류에는 스냅샷 복원이 적용된다. 기존 HWPX 경로의 검증은 동일하다.

Windows GNU 공식 준비 엔진 2d33cc40da36477e와 기존 오프라인 캐시를 사용했다. 래퍼 검사는 cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --lib table_rows::tests -- --nocapture 로 10/10 통과. 정상 HWP 원시 스트림 1329바이트·46레코드는 편집 전 재구성과 일치했다. 공개 경로는 native_hwp_table_join.rs를 작은 라이브러리 하니스로 실행해 확인했다. 첫 하니스는 Undo 재인코딩을 최초 변환 직후 CFB 바이트에 비교해 실패했다. 재인코딩은 열어 둔 편집 전 모델의 인코딩과, 디스크 원본은 최초 바이트와 각각 비교한다.

로그는 build/rhwp-wrap/a042-ai의 n008-final-wrapper.log, n008-public-harness.log, n008-app-check.log다. 새 편집기 링크나 Win32 모달 실행, 외부 한컴 생성 HWP, 전체 Cargo는 수행하지 않았다.
