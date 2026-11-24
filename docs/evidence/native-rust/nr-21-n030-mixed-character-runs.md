# N030 혼합 글자 모양 경계

기준 ccdc37f1bd2dbc357ae357d918dda138ab012e1b. 공식 엔진 14adbbf83c779371의 패치 255개 해시를 모두 대조했다. 기존 정규 Rust 모델 요청 조립·편집 확인 회귀의 합성 HWP·HWPX 첫 문단에 굵게·기울임인 저장 문자 모양 구간을 넣었다.

같은 저장 구간 내부의 한글 한 글자를 같은 UTF-8 바이트 길이·Unicode 스칼라 수의 한글로 치환했다. 저장·재열기에서 본문, 구간 내부 및 양옆의 글자 모양, 문단 기하와 스타일, 다른 구역·표 셀 및 원본을 대조했다. 단일 Undo 뒤 전체 직렬화가 기준과 일치했다. 겹친 두 편집 슬롯, 미조회 범위, 다른 구역과 범위 확장은 거절됐다.

서식 경계를 가로지르는 별도 재현에서 첫 문단의 일반 글자와 굵게·기울임 글자가 섞인 '동일한'을 같은 길이의 '가나다'로 바꾸는 승인 제안은 HWP·HWPX 모두 적용됐다. 그 뒤 조사한 위치의 글자 모양은 기준과 달랐다. 재현 후 Undo로 원복했다. 서식 경계 거절은 확인되지 않았으며 이 후보는 제품 범위를 넓히거나 수정하지 않는다. 길이가 다른 치환의 서식 보존은 이 시험의 범위 밖이다.

다음 Windows 오프라인 명령을 같은 엔진 캐시와 폐기 프로필에서 실행했다.

    cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --test native_r10_context_boundary n030_initial_request_and_followup_respect_the_approved_span -- --exact --nocapture --test-threads=1

표적 1건 통과, 실패 0건. 시험은 진단의 결함을 별도로 출력한다. 로그 build/rhwp-wrap/n030-mixed/final.log SHA-256 21807048c11d84a86ff6fc09accd4e716b5e9d4adbbcbbd1aaab8aaa0b5fba2c. 제품 소스, 실제 공급자, 신규 메뉴 및 전체 빌드는 범위 밖이다.
