# N030 승인된 짧은 본문 범위의 원자 적용

기준 19c809bdc76e0396182d10ac86b4c2ee29db8c09. 공식 엔진 14adbbf83c779371의 패치 255개 SHA-256이 모두 일치했다. 기존 4,000 스칼라 회귀에서 합성 HWP·HWPX 원본을 파일로 열고, 별도 승인에서 첫 구역의 한 글자만 편집 범위로 허용했다. 양옆을 포함해 읽어도 승인 범위는 한 글자에 한정됐다. 인접 범위 확장과 다른 구역의 동일 문장은 조회 경계 및 확인 후 적용 경계 양쪽에서 거절됐다.

정규 OpenAI 요청 조립기의 메모리 전송 입력과 편집 확인에 선택한 한 글자만 전달됐다. 합성 응답은 실제 세션 확인과 사본 재열기 사전 검사 및 원자 적용을 거쳤다. 적용 리비전은 한 번 증가했다. 같은 형식 사본에서 대상 문장과 비대상 구역·표 셀을 확인했다. 원본 디스크 바이트가 유지됐으며 Undo 한 번 뒤 전체 직렬화가 기준과 일치하고 추가 Undo는 없었다.

기준의 통합 테스트는 경로로 포함된 스타일 승인 모듈이 실제 document_tabs를 찾지 못했다. 테스트 모듈 등록만 보완했다. Windows 오프라인 캐시와 폐기 프로필에서 다음을 실행했다.

    cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --test native_r10_context_boundary n030_initial_request_and_followup_respect_the_approved_span -- --exact --nocapture --test-threads=1

HWP·HWPX를 포함한 표적 1건 통과, 실패 0건. build/rhwp-wrap/n030-atomic/final.log SHA-256 888086a80cb8453ee9fb6cf295d60a33b0fea136352ab06a56fb8d39da42856e. 실제 외부 호출, 신규 메뉴 및 전체 빌드는 실행하지 않았다.
