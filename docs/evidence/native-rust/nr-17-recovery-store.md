# NR-17 Windows 자동 복구 저장소 검증

2026-11-23 · Windows x64 GNU

자동 복구 저장소는 전용 폴더에 버전·형식·바이트를 저장한다. 원본 경로 없이 SHA-256으로 검증하고 같은 폴더에서 원자적으로 게시한다. 손상·절단과 버전 충돌을 거절하고 지정 복구본만 폐기한다. 앱 라이브러리 저장소 검사 4개가 통과했다. 별도 프로세스 게시와 재열기, 임시 파일을 쓰던 합성 프로세스 종료, Windows 교체 잠금 해제 후 재시도를 확인했다. 독립 검사에서는 실제 HWP·HWPX 샘플도 이 저장소에서 동일한 바이트로 읽었다. 실제 사용자 복구 폴더는 사용하지 않았다. 창 연결과 전체 앱 재시작 복원은 후속 작업이다. [복구 저장소 계약](../../../apps/editor-native/.dosa/adapters/recovery_store.md)

`build/native-main-migration/undo-probe/app-recovery-store.log`의 SHA-256은 `1a3467a093f4aac5b26a7a4049961a27b8952dc03bf2531899412ded19a0c792`다. 실제 두 형식 샘플을 포함한 `build/rhwp-wrap/recovery-store-probe/test.log`의 SHA-256은 `c068c1cc6fe8857f26d230e8be6c0440746c3e0fdd24abddbbbd1e68a53ccbe7`다.
