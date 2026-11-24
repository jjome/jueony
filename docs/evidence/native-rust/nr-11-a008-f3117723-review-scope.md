# NR-11 A008 다음 문단 스타일 검토 범위

기준은 `f3117723f4c617c7d1a0ee07ea64d277ebf84dc4`, 고정 엔진은 `14adbbf83c779371` (255패치)이다. 기존 합성 승인에서 앱이 현재 문단 스타일을 고정하고 같은 문서의 유효한 문단 타입 정의만 대상으로 받는다. 표시 이름이 비었거나 중복된 정의를 거절하고 업무 ID·리비전을 승인과 함께 대조한다. 외부 파일 바이트가 바뀌면 기존 사본 검사 경계에서 적용을 거절한다. 제품 메뉴나 AI 레지스트리 변경은 없다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a008-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_next_paragraph_style_enter_and_history_roundtrip synthetic_next_style --nocapture --test-threads=1
```

기존 Windows GNU 캐시를 복사하고 `CARGO_PROFILE_DEV_DEBUG=0` 및 `CARGO_PROFILE_TEST_DEBUG=0`을 사용한다. 로그는 `build/rhwp-wrap/a008-f3117723-win32.log`와 `build/rhwp-wrap/a008-f3117723-memory.log`다. 제품 A008 승인 진입과 한컴 직접 비교는 후속 범위다.

표적 3건 통과. 합성 검사는 실제 임시 업무 저장소의 리비전 변경, 외부 원본 교체, 양쪽 글자 타입 및 중복 표시 이름 거절을 확인했다. 격리 Win32에서는 양형식의 문단 끝 Enter 뒤 새 문단 스타일, 중간 분할, 저장 후 재열기, Undo/Redo를 확인했다. 링크 검사는 가용 메모리 4,175,104 KiB에서 시작했다.
