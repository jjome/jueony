# N030 저장 글자 모양 보호와 A033 기준 합류

기준 12fb75ed24705a85e2361ec4371789953ea3fc27, 이식 원본 9c78d339352322c1abb8d88714ee2868cc900f8b. A033 제품 코드와 기존 회귀는 그대로 유지했다. R10 상대 경로 시험에서 SolidBackgroundAgentReview 선언을 하나만 남기고, 현재 기준에 필요한 바탕쪽 선·셀 너비 UI 타입 참조를 시험 shim에 추가했다.

HWP·HWPX 각각에서 4,000번째 비 BMP 문자와 직전 한글을 한 범위씩 승인 캡처했다. 글자 안쪽 UTF-8 바이트에서 시작하거나 끝나는 범위는 래퍼와 Agent 양쪽에서 InvalidRange였다. 4,001개 요청은 InvalidRange, 이미 4,000개를 읽고 새 스칼라에 닿는 중첩 요청은 BudgetExceeded로 확인했다. 서로 다른 저장 글자 모양을 가로지르면 ProtectedRange이며, 한 구간 내부 치환·사본 재열기·Undo 회귀도 통과했다.

고정 엔진 14adbbf83c779371의 패치 255개 해시가 일치했다. 가용 메모리가 2GiB 미만일 때는 링크를 보류하고, 2,313,348 KiB에서 R10 표적만 시작했다.

    cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --test native_r10_context_boundary -- --nocapture --test-threads=1

R10 43건 통과, 실패 0건. 같은 타깃 cargo check도 통과했다. 전체 빌드와 A033의 별도 Win32 메뉴는 재실행하지 않았다. 실행 로그 build/rhwp-wrap/n030-a033/final.log SHA-256 0934a2367d36b23e0d8df76dcbf28e08ded0d6d885595cf5bcf68adc3e439006.
