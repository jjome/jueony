# NR-13 G099 쪽 번호 재시작과 상속 소유

기준 `127f87daf87d02c8475fd7f3779ab98a36c1045f`, 고정 엔진 256패치 `2d33cc40da36477e`. 두 쪽·두 구역 합성 문서에서 첫 구역에 홀수와 짝수 머리말을 따로 선언하고 둘째 구역은 표시 번호 7 또는 8로 시작한다.

HWP와 HWPX 저장·재열기 후 물리적 둘째 쪽에서 두 경우 모두 표시 번호, 조판에 실제 나타난 머리말, 공개 래퍼가 반환한 첫 구역 선언의 홀짝이 일치했다. 둘째 구역의 직접 선언 조회는 비어 있었다. 표시 7에서 홀수 선언, 표시 8에서 짝수 선언을 반환했다. 제품 변경이 필요하지 않아 읽기 전용 회귀만 추가했다.

Windows 오프라인 고정 캐시에서 `inherited_stories_follow_the_restarted_displayed_page_number --test-threads=1 --nocapture`를 실행했다. 표적 1개와 형식·시작 번호 네 조합 통과. `build/nr13-g099-restart/wrapper.log` SHA-256은 `4c10e57b83ef4a5a1f3c32616ffdefc606fe9035ee8f12209eab3f31619954b5`이다. 엔진을 준비한 환경에서는 `cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml inherited_stories_follow_the_restarted_displayed_page_number -- --test-threads=1 --nocapture`로 재현한다. Win32 선택 복원 UI 및 별도 한글 앱은 실행하지 않았다.
