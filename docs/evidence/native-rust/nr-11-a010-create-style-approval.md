# NR-11 A010 문단 스타일 생성 내부 승인

기준 `f23ddfe0d38599a3dad459c745d29708feb705ac`, 고정 엔진 `14adbbf83c779371`(255패치). 내부 승인 모듈은 문서의 원본 문단 스타일 ID, 현재 탭과 리비전, 새 이름을 고정한다. 동일 형식 폐기 사본에서 기존 생성 포트를 호출해 글자 스타일 원본과 NFC 중복 이름을 거절한다. 사본을 재열어 기존 문단 스타일 목록, 이름·다음 링크·모양 ID와 쪽 배치가 유지되고 새 정의의 두 모양 ID가 원본과 정확히 같은지 검사한다.

승인 객체는 한 번만 소비한다. 적용 직전 편집기·문서·리비전·탭과 원본 파일을 확인한 뒤 기존 단일 편집 포트를 호출한다. 제품 메뉴 및 공용 승인 레지스트리에는 등록하지 않았다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a010-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- a010_create_style_approval body_style_creation_and_popup_application_have_separate_history --nocapture --test-threads=1
```

기존 GNU 캐시, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`을 사용했다. 로그는 `build/rhwp-wrap/a010-approval.log`, 가용 메모리 기록은 `build/rhwp-wrap/a010-approval-memory.log`다.

표적 2건 통과. HWP·HWPX에서 동일·NFC 동등 이름, 글자 스타일 원본 및 다른 탭 거절, 취소, 사본 재열기, 승인 한 번과 오래된 재승인 거절을 확인했다. 한 Undo 후 인코딩 바이트와 디스크 원본이 유지됐다. 기존 Win32 생성 메뉴 회귀도 통과했다. 가용 메모리 3,806,704 KiB에서 링크 검사를 시작했다.
