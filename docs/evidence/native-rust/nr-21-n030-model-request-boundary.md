# N030 본문 조회와 정규 모델 입력 경계

기준 da29ebae50ec7ddad0570fc8acc57e8ef3292d81. 준비 엔진 14adbbf83c779371의 패치 SHA-256 255개를 대조해 불일치 0건을 확인했다.

합성 HWPX 두 구역에 같은 문장을 배치하고, 다른 본문에는 합성 이름과 4,000자를 넘는 미조회 텍스트를, 표 셀 문단에는 별도 보호 표지를 넣었다. 시험이 구성한 최초 입력은 본문 주소와 예산만 담으며 정규 OpenAiResponses::generate_body_tools_with의 실제 JSON을 메모리 전송에서 대조했다. 이후 조회한 첫 구역의 승인 문장 한 번만 후속 입력에 담겼다. 두 번째 구역의 동일 문장은 범위 밖으로 거절됐다. 확인 데이터에는 첫 구역·문단의 한 변경만 표시됐으며, 승인이 없거나 취소하면 확인이 소비되지 않고 원본 직렬화가 보존됐다. 최초·후속 payload에서 합성 이름, 미조회 긴 원문, 본문 조회 범위 밖 표 셀 표지가 모두 빠졌다.

기존 양형식 시험에서 한 구역의 주소 목록은 한 페이지에 최대 40문단이며 다음 주소 페이지를 요청할 수 있다. 누적 조회 제한은 서로 다른 본문 문단 최대 40개 및 새로 읽는 Unicode 스칼라 최대 4,000개다. 겹친 범위는 새 스칼라만 계산한다. 편집 확인에는 로컬 승인 범위와 조회 범위가 모두 필요하다. 주소·예산 구성은 시험 오케스트레이션이며 출시 메뉴의 자동 조회나 모델 읽기 도구 연결을 추가하지 않았다.

Windows 폐기 프로필과 동일 엔진의 기존 Cargo 캐시에서 다음 두 표적만 실행했다.

    cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --test native_r10_context_boundary --test native_n030_document_context -- --nocapture --test-threads=1

R10 39건 및 N030 양형식 1건 통과. 실패 0건. build/rhwp-wrap/n030-request/final.log SHA-256 0270c072247425b8ffeba7bab0e0d5497dde9129bacc12af43e24d93d3eb2341.
