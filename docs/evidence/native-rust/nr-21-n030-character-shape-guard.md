# N030 Agent 저장 글자 모양 경계 보호

기준 47baa048922e73b448acf3af8d35a5b032a16133. [이전 재현](nr-21-n030-mixed-character-runs.md)에서 HWP와 HWPX 모두 서로 다른 저장 글자 모양을 가로지르는 같은 길이 치환이 적용되고 기존 모양이 바뀌었다.

Agent 캡처는 UTF-8 본문 범위를 기존 래퍼의 스칼라·저장 글자 모양 ID 순회로 검사한다. 서로 다른 ID가 범위에 포함되면 제안 준비에서 ProtectedRange로 거절한다. 빈 삽입 범위와 일반 수동 편집은 기존 계약을 따른다. 일반 서식·붙여넣기·글꼴 변경이 공유하는 검사 동작도 유지했다.

양형식 합성 회귀는 기존 재현 범위와 장문 혼합 선택이 모두 거절되고 원본 직렬화가 유지되는지 대조했다. 같은 구간 내부의 동일 길이 한 글자 치환은 정규 승인·원자 적용을 거쳐 사본 재열기에서 본문·글자와 문단 서식·이웃 구역·원본 및 단일 Undo가 보존됐다. 겹친 슬롯·미조회 범위·다른 구역 거절을 유지했다.

공식 엔진 14adbbf83c779371의 패치 255개 해시가 일치했다. Windows GNU 폐기 프로필과 기존 오프라인 캐시에서 다음을 실행했다.

    cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --test native_r10_context_boundary --test native_character_format -- --nocapture --test-threads=1
    cargo check --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --bin jueony-editor-native

격리 표적 48건 통과, 실패 0건. 일반 바이너리 체크 종료 코드 0. build/rhwp-wrap/n030-style-guard의 test.log SHA-256 5efc7948df523bc22171b709851e4159108b58e2970a9905fc66d1bd6a1b2eae, check.log SHA-256 d2f7585e76dad33da1327dd0f596d828a56211f90928a78df01517c081470e35. 전체 Cargo, 실제 외부 모델, 길이가 다른 치환의 서식 보존은 미검증이다.
