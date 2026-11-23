# NR-21 · NR-24 본문 도구 묶음 승인

작업 14 · G081, G082, G083, N031, N032의 부분 범위

호출자는 응답을 기다리기 전에 열려 있는 편집기와 미저장 본문 버전, 허용할 UTF-8 범위를 캡처한다. 합성 응답의 각 교체 요청은 허용 범위의 슬롯 번호와 교체 문자열을 제안한다. 사용자가 각 변경의 전후 값을 확인하고 묶음을 승인하면 한 번만 적용할 수 있다. 승인 전후 모두 값을 버리면 취소할 수 있다.

현재 편집기, 활성 문서, 리비전, 범위 목록과 문단 지문을 다시 확인한다. 겹친 범위와 같은 슬롯을 반복 요청하면 심사를 거절한다. 실제 적용은 승인된 원본 좌표를 유지하기 위해 뒤쪽부터 진행한다. 네이티브 편집 중 오류가 발생하면 적용 전 체크포인트를 복원한다. 성공한 묶음은 Undo 한 번으로 복원된다.

문서, 참고 자료 및 도구 출력의 문장은 데이터로 취급한다. 삽입할 문자열에 도구 호출처럼 보이는 내용이 있어도 본문 리터럴로만 사용한다. 어댑터에서 구조화된 응답을 연결할 때 지원 도구 이름과 인자를 검증하고, 호스트의 사용자 입력에서만 승인 값 생성을 호출해야 한다. 파일 경로, 자격 증명, 네트워크 대상은 이 모듈의 도구 입력에 포함되지 않는다.

합성 검사는 본문 편집 권한의 로컬 경계를 다룬다. 실제 계정에서는 제공자의 도구 지원, 전송 승인 및 응답 매핑을 검증해야 한다. 기관 환경에서는 허용 endpoint, 망·계정 정책, 문서 전송 범위, 로그 및 토큰 보관, 모델이 자료 속 지시를 따르는 경우의 승인 흐름을 확인해야 한다. 실제 다중 도구 반복·재계획, Windows 승인 화면 연동과 대화형 취소도 후속 통합 조건이다.

## 재현

고정 rhwp 커밋은 `1a76570e833917d15817415a53c09ad61ab3203f`이며 준비 소스 ID는 `1bf746d86ab660f6`이다. `build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json`의 SHA-256은 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`다. 준비 매니페스트의 커밋과 패치 해시를 체크아웃과 비교한 뒤 복사했다.

Git worktree의 무시 경로 `build/rhwp-wrap/agent-review-batch-probe`에서 독립 Cargo 프로브를 실행한다. 기존 `agent-review-probe`의 `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `verify.ps1`을 같은 깊이로 복사한다. 매니페스트의 의존성에 `tempfile = "=3.27.0"`을 추가한다. `verify.ps1`의 `.tools` 경로를 준비된 원래 작업 폴더에 연결하고 `--target-dir`와 `TEMP`를 프로브 디렉터리 아래에 둔다. 이 프로브는 `src/lib.rs`에서 앱의 `agent_review.rs`를 불러 `cargo test --offline --jobs 2 --target x86_64-pc-windows-gnu --manifest-path <probe>/Cargo.toml --target-dir <probe>/target`으로 실행한다. 이전 lock을 사용하면 오프라인 인덱스에서 yanked된 기존 고정 버전을 유지할 수 있다.

## Windows 표적 검사

Rust 1.93.1 Windows GNU에서 원래 작업 폴더의 Cargo fingerprint `jueony-editor-native-89f280583d51f834`에 기록된 의존성 아티팩트를 읽기 전용으로 재사용했다. `rustc --target x86_64-pc-windows-gnu --edition 2024 --crate-type rlib`로 현재 편집기 라이브러리를 컴파일한 뒤, 같은 도구로 `rustc --test` 프로브를 빌드해 실행했다. 기존 단일 요청 검사 5개와 새 묶음 검사 3개가 통과했다. HWP·HWPX의 임시 파일 저장·재열기, Undo/Redo, 취소·무변경, 오래된 리비전, 편집기 및 범위 변경, 권한 밖·중복·겹침과 중간 적용 실패를 검사했다. `git diff --check`도 통과했다.

실행 로그는 `build/rhwp-wrap/agent-review-batch-probe/cache-test.log`에 있으며 SHA-256은 `e6d9d2650a55fba63db2f1ab679a5a7ded9db3e6b3b980018e4f8dc8e62f6ff3`이다.
