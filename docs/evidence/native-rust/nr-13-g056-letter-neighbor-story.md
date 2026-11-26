# NR-13 G056 Letter 가로 전환과 다음 구역의 머리말·꼬리말

기준 `785e56e7d`, 고정 엔진 256패치 `2d33cc40da36477e`. 합성 문서의 일반 본문 첫 구역을 A4 세로에서 Letter 가로로 변경하고 같은 형식으로 저장·재열기한 뒤 A4 세로로 복귀한다. 다음 구역에 실제로 표시되는 머리말·꼬리말을 각각 하나씩 두었다.

HWP와 HWPX 모두 변경 직후와 재열기 후 다음 구역의 용지 설정, 2쪽 구성 및 페이지 투영이 정확히 같았다. 페이지 투영 비교에는 머리말·꼬리말의 문자열과 위치가 포함된다. 첫 쪽의 설정 및 렌더 치수는 Letter 가로 79,200 × 61,200, A4 세로 59,528 × 84,186 HWP 단위와 일치했다. 지원되는 용지 편집의 결함은 재현되지 않아 회귀만 추가했다.

고정 매니페스트와 잠금 파일을 대조한 Windows 오프라인 래퍼 표적 `rhwp::page_setup::tests --test-threads=1 --nocapture` 4개 통과. `build/nr13-paper-story/wrapper.log`의 SHA-256은 `c00ef8de4112011516d5e9203f258861d9ad32b397529e3106041284dfac0719`이다. 준비 엔진을 연결한 환경에서 `cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml rhwp::page_setup::tests -- --test-threads=1 --nocapture`로 재현한다. Win32 및 별도 한글 앱은 실행하지 않았다.
