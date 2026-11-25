# NR-17 업무 Git 이력의 원본 복원 서비스

기준 `1d4442f4bce75ed3262134e62b876408d501480b`. `Jueony::review_workspace_restore`는 활성 업무와 개정, 현재 편집기·문서 개정, 확인된 파일 지문과 경로, 이력 문서 ID·형식·Git 버전 ID를 묶는다. 명시 승인으로 만든 토큰을 `apply_workspace_restore`가 한 번 소비한다. UI는 반환된 새 문서 버전으로 탭을 교체해야 한다. 서비스는 복원 승인 화면을 추가하지 않는다.

적용은 현재 업무, 이력 참조와 원본을 재확인한다. 기존 업무 파일·조상 보호 및 파일 바인딩의 원자 교체·읽기 검증을 사용한다. 선택한 이력 원본을 새 편집 모델에 먼저 열어 보고, 인코딩하지 않은 동일 바이트를 디스크에 쓴다. 교체가 확인되면 기존 문서 핸들을 폐기하고 새 핸들을 영수증에 넣는다. 새 파일 지문을 같은 이력 문서 ID에 연결하고 `restore-…` 버전을 기록한다. 디스크 성공 이후 이력 오류는 영수증과 별도로 반환한다.

합성 Windows 표적은 `apps/editor-native/tests/native_workspace_history_restore.rs`다. HWP/HWPX의 원시 바이트, 동일 문서 ID, 형식 불일치, 잘못된 문서의 버전, 승인 취소, 작업 공간 변경, 늦은 파일·상위 폴더 보호, 외부 수정과 오래된 문서 핸들을 대조한다. 후속 이력 실패는 `workspace_history_restore::tests::history_failure_after_disk_commit_returns_the_restored_session`에서 기록기 오류를 주입한다.

준비 엔진 `2d33cc40da36477e`의 패치 256개와 기존 Gitoxide 오프라인 캐시를 사용한다. 명령의 공통 옵션은 아래와 같다. 편집기 EXE 전체 링크를 피하려면 통합 표적의 본문을 임시 example로 복사하고 `#[test]`를 제거한 뒤 함수명을 `main`으로 바꾼다.

```powershell
cargo run --release --locked --offline -j 1 --config profile.release.opt-level=0 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr17-restore/target --example nr17_restore_probe
cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr17-restore/target --lib workspace_history_restore::tests::history_failure_after_disk_commit_returns_the_restored_session
```

두 명령 모두 Windows에서 종료 0. 합성 원본 복원은 HWP/HWPX 각 1건, 이력 오류 주입은 1건 통과했다.

- build/rhwp-wrap/nr17-restore/restore-local.log — SHA-256 43e306d1476860f88d5f135913dffd3fce1146ba2e85bfd810db1299113aa8fa
- build/rhwp-wrap/nr17-restore/history-failure.log — SHA-256 ffdf85d79b26004c56dcf0ecc3ea35cc81f65d090ba1979af46f945025aede91

첫 실행은 외부 오프라인 캐시 디렉터리가 사라져 os error 267로 중단됐다. 최종 실행은 지정 작업트리 안에 복사한 캐시를 사용했다. Win32 메뉴, 실사용 파일·프로필, 전체 앱 링크, 운영 계정은 검증 범위에서 제외했다.

## 11ce96a4 통합

`Registry::register`와 복원 전용 `bind`는 같은 no-clobber 게시 함수를 사용한다. 최초 저장 등록은 같은 지문을 먼저 등록한 실행의 ID를 반환한다. 이미 알려진 ID를 이어 쓰는 저장과 복원은 다른 ID가 있으면 충돌을 반환한다. 기존 `Registry::record_save`와 보류 이벤트의 재시도는 유지했다.

위 공통 Cargo 옵션으로 `test --lib automatic_history`, `test --lib workspace_history_restore`, 양형식 복원 example을 순서대로 실행한다. 새 회귀는 같은 지문의 최초 등록 경쟁에서 승자 ID를 재사용하는 경우와 복원 및 기존 ID 저장의 불일치 거절을 대조한다.

Windows 오프라인에서 자동 이력 3건(기존 저장 재시도와 AI 승인 이력 포함), 복원 후 이력 오류 주입 1건, 합성 HWP/HWPX 원시 복원 각 1건이 통과했다. 로그 build/rhwp-wrap/nr17-restore/integration-11ce96a4.log, SHA-256 ea9d140fceec5aa1d5bec55f649ff8464664cd33dd436feb9c3c08aea062f25a.
