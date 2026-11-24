# NR-11 G037 · A008 다음 문단 스타일

기준은 `0f7f45b5`다. 엔진에 이미 저장된 문단 스타일의 다음 ID를 사용한다. 일반 본문의 문단 끝에서 나누면 새 문단에 유효한 다음 스타일의 문단·글자 모양을 적용한다. 중간 분할은 기존 스타일과 이어지는 글자 모양을 유지한다. 자기 연결, 없는 다음 ID, 글자 스타일을 가리키는 링크는 기존 분할을 사용한다. 순환 연결은 Enter마다 한 링크씩 이동한다.

분할과 다음 스타일 적용은 기존 편집 이력 한 건으로 실행한다. 문자 모양이나 문단 모양이 계획과 다르면 엔진 체크포인트가 복원된다. 기존 붙여넣기와 강제 쪽 나누기는 각각의 포트를 계속 사용한다.

고정 Windows GNU 환경에서 `cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib paragraph_alignment -- --nocapture`를 실행했다. **12건 통과**. 양형식에서 이모지 뒤 중간 분할과 문단 끝 분할, 문단·글자 모양과 옆 본문 유지, 순환, 자기 연결, 없는 ID와 글자 정의 대상, 체크포인트 복원을 확인했다. 로그는 `build/rhwp-wrap/next-style-wrapper.log`다.
