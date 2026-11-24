# N030 Unicode 스칼라와 삽입점의 조회 경계

기준 e1215f1b72e100fa6677de0ab4aef1b80f7cea6d. 기존 정규 OpenAiResponses 요청 조립 및 로컬 편집 도구 회귀에서 HWP와 HWPX를 각각 재열었다. 최초 합성 입력은 주소와 예산만 담는다. 후속 입력과 승인창 데이터는 첫 구역의 승인 범위 하나만 담고, 다른 구역의 동일 문장, 승인되지 않은 이름, 미조회 꼬리와 보호 범위의 표 셀 문단은 전송하지 않는다.

첫 승인 범위는 한글과 마지막 이모지까지 정확히 4,000 Unicode 스칼라다. 이어 읽으면 예산 초과다. 문단 안의 이모지 직후 UTF-8 삽입점을 왼쪽만 또는 오른쪽만 읽으면 거절했고, 별도 조회에서 인접한 양쪽 스칼라를 모두 읽으면 허용했다. 삽입 검사는 로컬 범위 검사이며 실제 삽입 쓰기를 실행하지 않는다. 기존 교체 확인은 한 범위만 생성하고 취소 시 원래 직렬화 바이트를 유지한다.

공식 엔진 14adbbf83c779371의 패치 255개 SHA-256을 대조했다. Windows 오프라인 동일 캐시와 폐기 프로필에서 다음을 실행했다.

    cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --test native_r10_context_boundary n030_initial_request_and_followup_respect_the_approved_span -- --exact --nocapture --test-threads=1

표적 1건 통과, 실패 0건. 시험 내부에서 HWP와 HWPX를 각각 실행했다. build/rhwp-wrap/n030-scalar/test.log SHA-256 8ad4f3341c643e6cf7079f24a9d56504c757e607fea1a7cced7e400f7fc1c281. 실제 외부 호출, 새 메뉴 및 전체 빌드는 실행하지 않았다.
