# NR-17 Windows 자동 복구 저장소 검증

2026-11-23 · Windows x64 GNU

자동 복구 저장소는 전용 폴더에 버전·형식·바이트를 저장한다. 원본 경로 없이 SHA-256으로 검증하고 같은 폴더에서 원자적으로 게시한다. 손상·절단과 버전 충돌을 거절하고 지정 복구본만 폐기한다. 앱 라이브러리 저장소 검사 4개가 통과했다. 별도 프로세스 게시와 재열기, 임시 파일을 쓰던 합성 프로세스 종료, Windows 교체 잠금 해제 후 재시도를 확인했다. 독립 검사에서는 실제 HWP·HWPX 샘플도 이 저장소에서 동일한 바이트로 읽었다. 실제 사용자 복구 폴더는 사용하지 않았다. 창 연결과 전체 앱 재시작 복원은 후속 작업이다. [복구 저장소 계약](../../../apps/editor-native/.dosa/adapters/recovery_store.md)

`build/native-main-migration/undo-probe/app-recovery-store.log`의 SHA-256은 `1a3467a093f4aac5b26a7a4049961a27b8952dc03bf2531899412ded19a0c792`다. 실제 두 형식 샘플을 포함한 `build/rhwp-wrap/recovery-store-probe/test.log`의 SHA-256은 `c068c1cc6fe8857f26d230e8be6c0440746c3e0fdd24abddbbbd1e68a53ccbe7`다.

앱 통합 검사 1개에서 실제 HWP·HWPX 복구본을 새 문서 ID와 첫 버전으로 여는 것을 확인했다. 두 형식 모두 기존 경로에 저장할 수 없고 새 이름으로 저장할 수 있었다. 복구본 폐기 뒤에도 원본과 새 파일이 그대로 남았다. `build/rhwp-wrap/test-editor-recovery-flow.log` SHA-256은 `a245493d7566bf58bab80b8aa43f4698704a38092def8b5b3c86fbf3a17f72cb`다. [새 초안 복구 통합 검사](../../../apps/editor-native/tests/native_recovery_flow.rs)

Windows 시작 시 `LocalAppData/Jueony/NativeRecovery`에서 무결성이 확인된 초안을 보여 준다. 취소와 건너뛰기는 복구본을 유지한다. 손상된 초안은 제시하지 않는다. 앱 창 Windows 테스트 54개 중 복구 테스트에서 새 이름 저장과 원본 보존, 전용 폴더 생성 경계와 손상 처리, 후보 확인 선택을 검증했다. 별도 Windows 모달 검증에서는 소유 창을 확인한 후 기본 취소와 기본 아니요를 확인했다. `build/rhwp-wrap/test-editor-startup-recovery.log` SHA-256은 `396048dabd8a3af3eee4a1ca1b9e6ea9a0537b73b815c0b2c8eefe764afa6b52`이며 별도 `recovery-prompt-probe/modal.log` SHA-256은 `c0618af63e943ceb57bbcb63588687a56d0d9601481931fdcd2ad2b4eaa8e47c`다. [Windows 시작 안내](../../../apps/editor-native/.dosa/recovery_prompt.md)

Windows 창 타이머는 같은 편집 버전이 3초간 유지되면 복구 파일 게시를 시작한다. 테스트 1개에서 저장된 문서를 캡처하지 않고, 타이머가 안정된 두 버전을 같은 복구 ID로 쓰는 것을 확인했다. 전용 임시 폴더에서 마지막 버전의 한글을 새 문서로 열었다. `build/rhwp-wrap/test-editor-auto-recovery.log` SHA-256은 `3959d081960238ca189228d09f3018f5243f4072a7bb51a2f9a11aefef97bd50`다. 편집기 프로세스의 종료와 재시작은 아래 회귀에서 검증했다. [자동 복구 타이머](../../../apps/editor-native/.dosa/auto_recovery.md)

파일 메뉴의 자동 복구본 관리에서 검증된 복구본을 새 초안으로 열 수 있다. 폐기 확인은 기본값을 아니요로 두고, Windows 파일 잠금 실패 시 복구본을 유지한다. 손상된 복구본을 열지 않으며 명시적으로 지정한 항목만 폐기한다. 같은 문서에서 복구본을 폐기하면 그 버전은 다시 만들지 않고 다음 편집 이후 새 복구 ID를 발행한다. 이 동작을 포함해 Windows 최적화 편집기 테스트 80개가 통과했다. `build/rhwp-wrap/test-editor-recovery-manager-integrated.log` SHA-256은 `aad20b814f99dac0b07343240b85547b82dc532f07baf4ae5a4753b62c32ed5f`다. [자동 복구본 관리](../../../apps/editor-native/.dosa/recovery_manager.md)

HWP·HWPX 각각 Windows 편집기 테스트 자식에서 원본을 열고 확정 한글·이모지를 입력했다. 1초 창 타이머가 게시한 복구본을 확인한 후, 부모가 생성한 편집기 프로세스만 강제 종료했다. 다음 편집기의 시작 모달에서 복구를 선택해 제목 없는 미저장 문서, 원래 형식과 원본 바이트 보존을 확인했다. 테스트 전용 임시 프로필을 사용했다. `build/rhwp-wrap/test-editor-native-forced-recovery.log` SHA-256은 `266e7ff066ad25b4fe2626e9deb7910f68823abe04ba258d64fe75453a3241e2`다. [편집기 강제 종료 회귀](../../../apps/editor-native/.dosa/recovery_process_test.md)
