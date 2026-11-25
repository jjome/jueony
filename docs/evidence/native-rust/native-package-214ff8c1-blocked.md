# 214ff8c1 Windows 배포 검사 중단

제품 `214ff8c1336212cb64a7f30cd8d8f2bdf53ed282`, 트리 `f052261440f2030eb99c73569396c25735e7f671`, 로컬 ref `codex/jueony-package-214ff8c1`. 독립 스냅샷의 변경 경로 325개를 Git 블롭과 대조했다. 공식 256패치 엔진 `2d33cc40da36477e`의 실제 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다.

기존 Windows GNU 캐시에서 `cargo check --release --all-targets --offline --locked --jobs 1`은 종료 101이었다. `window_document_view.rs:137,384,385`의 `Result<(), ViewPreferencesError>`가 Windows의 단일 타입 인자 별칭으로 해석되어 E0107이 발생했다. 호출과 패턴에서 E0308이 이어졌다. 좁은 수정 후보는 N016의 세 타입 위치에서 `std::result::Result`를 명시하는 것이다. 정확 제품 기준을 유지하기 위해 적용하지 않았다.

정규 빌드, 새 키트, 기본 스위트는 시작하지 않았다. 따라서 새 바이너리 지문이나 Cargo 통계는 없다. 기존 712b8287 키트의 실행 파일 세 종과 매니페스트, 고정 입력 지문은 전후 일치했다. 캐시 소스는 원래 기준으로 복원했다. 로그 및 타르 지문은 `build/rhwp-wrap/package-214ff8c1`에 있다.
