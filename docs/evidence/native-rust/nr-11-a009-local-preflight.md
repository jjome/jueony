# NR-11 / NR-21 A009 로컬 사전 검증과 승인 소비

기준 `87e666c8e7d408fb15c926f63af4493b3aa39da8`, 고정 엔진 `14adbbf83c779371`(255패치). Windows 내부 포트가 한 줄 이름으로 같은 형식의 사본을 먼저 수정하고 저장·재열어 정의 목록, 참조 범위와 쪽 배치를 비교한 뒤 검토 객체를 발급한다. 이름 또는 대상이 바뀌면 새 검토가 필요하다. 승인 객체는 복제할 수 없고 값으로 한 번 소비된다. 소비 시 앱 편집기, 문서 버전, 현재 탭 ID, 참조 범위와 디스크 원본을 다시 검사한다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native a009_synthetic_style_rename -- --nocapture
```

로그는 `build/rhwp-wrap/a009-local.log`다. 검사는 실제 격리 확인 창과 합성 탭 ID를 사용한다. 제품 창의 활성 탭 이벤트 전달, 신규 메뉴, 전송·루프백 추가는 후속 범위다.

**2건 통과.** HWP·HWPX에서 사본 사전 검증, 취소 시 지문 보존, 중복 이름·여러 줄·변경된 새 이름·다른 탭·다른 문서·오래된 버전 거절, 단일 Undo와 디스크 원본 보존을 확인했다. 동일 바이너리로 기존 `native_openai_a009_style_rename_winhttp --ignored --nocapture --test-threads=1`를 실행했다. 로그는 `build/rhwp-wrap/a009-local-wire.log`다.
