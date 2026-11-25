# NR-17 업무 이력의 제품 파일 저장 경계

통합 기준 `38e29cd18463488cf463bcd682ee602237bcfb29`. 검증된 이력 소스와 파일 어댑터의 출처는 `9b6244439dba02587ffab744a5d7e6274a7f6367`이다. 제품의 Windows Cargo 의존성에는 `jueony-document-history-gix`만 등록했다. Git CLI 시제품은 제출 브랜치에 포함하지 않았다.

`Jueony::save_workspace_document`는 기존 바인딩·편집 개정·형식 검사를 재사용한다. 디스크 읽기 검증을 통과한 `FileBinding`이 영수증과 원래 인코딩 버퍼를 후속 기록 콜백에 전달한다. 호출자가 명시한 업무는 최신 `WorkspaceStore` 상태에서 다시 확인한다. 업무 또는 이력 오류는 디스크 성공 영수증과 함께 별도 필드에서 반환된다. 디스크 오류나 `OutcomeUnknown`은 콜백에 도달하지 않는다. 기존 `save_document`와 `save_new_file` 호출은 이력 기록을 요청하지 않는다. 업무별 이름과 동일 이름 거절 정책은 기존 gix 서비스를 따른다.

Windows GNU Rust 1.93.1, 검증한 rhwp 원본과 패치 SHA-256 256개, 전용 캐시에서 `cargo check --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_workspace_history`를 실행했다. 실제 `Jueony`와 `WorkspaceStore`를 사용하는 표적이 타입 검사를 통과했다. 제품 테스트 EXE는 링크·실행하지 않았다. 별도 파일 어댑터 실행은 `apps/editor/native-storage-tests/Cargo.toml`의 `history`, `storage::tests` 필터를 사용했다. 빈 `PATH`에서 3건과 17건이 각각 통과했다. 합성 HWP/HWPX의 바이트, 업무 분리, 기존 대상 보존 및 이력 오류 후 디스크 성공을 확인했다. 미확정 오류는 어댑터 주입, 실제 공유 잠금은 하위 저장소에서 따로 검사했다.

Windows 대상 locked metadata와 feature tree는 gix 0.87.1의 `sha1`만 활성화함을 확인했다. gix 라이선스 선언은 MIT 또는 Apache-2.0이다. 별도 Git 실행 파일이나 새 설치 리소스가 코드의 요구사항에 없다. 전이 라이선스의 정규 고지, 설치본 크기·동작 실측, Git 미설치 Windows 설치 검증 및 백그라운드 pack은 후속 범위다. 공용 Win32 창과 패키징은 변경하지 않았다.

빌드·형식 검사와 실행 원시 자료는 `build/nr17-history-integration`의 `product-check*.log`, `history.log`, `storage-tests.log`, `backend-assets.json`, `backend-features.log`다.
