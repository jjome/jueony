# 22f2a247 Windows 배포 검사 중단

제품 `22f2a24749e01543427e40c75ac510d8c2a955e6`, 트리 `6a4d0fbe14ee7293542a9e548a388bda38cb1e66`, tar SHA-256 `d5c0c99f16dbbeffbc66d780eb980a20b75945b48f7ef6ba78609a6f5ca0fd2e`. 독립 소스의 변경 경로 112개를 Git 블롭과 대조했다. 공식 엔진 `2d33cc40da36477e` 256패치와 기존 캐시를 사용했다. 엔진 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이다.

Windows GNU에서 `cargo check --release --all-targets --offline --locked --jobs 1`은 종료 101이었다. 통합 테스트 `apps/editor-native/tests/native_r10_context_boundary.rs:92`가 현재 `SelectedWorkspaceCitation` 계약에 필요한 `source_identity: LinkedFileIdentity`를 합성 파일 픽스처에서 설정하지 않아 E0063을 냈다. 일반 제품 코드의 컴파일 오류는 로그에 없으며 일반 릴리스 빌드와 패키징은 전체 타깃 통과 조건이 충족되지 않아 시작하지 않았다.

원시 로그는 `build/rhwp-wrap/package-22f2a247/check.log`에 있다. 독립 캐시 소스를 원래 기준으로 복원했다. 기존 27e4b1bc 패키지와 오프라인 키트의 실행 파일 세 종 및 매니페스트 해시는 검사 전후 일치했다.
