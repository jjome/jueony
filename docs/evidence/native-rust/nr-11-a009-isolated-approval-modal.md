# NR-11 A009 격리 승인 창

기준은 `fbd33d5a3342c93faef14d45bd8d5cd6a8c4b73c`다. 테스트 전용 편집기 창을 만들고 기존 Agent 검토 모달의 두 실제 Win32 컨트롤에서 이름 전후, 정의 ID와 본문 주소 및 다음 스타일 링크를 읽어 비교한다. 테스트가 모달의 취소 또는 확인을 누른다. 기존 테스트 전용 승인 객체가 편집기 식별자와 리비전을 검증하고 승인한 사본을 저장·재열어 검사한다. 실제 파일 원본의 SHA-256과 Undo를 대조한다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native a009_synthetic_style_rename -- --nocapture
```

로그는 `build/rhwp-wrap/a009-modal.log`다. 실제 활성 탭 전환 이벤트, 제품 승인 큐 및 provider와 메뉴는 별도 범위다.

**1건 통과.** 두 형식에서 취소·확인 모두 실제 검토 모달을 열어 두 컨트롤의 전체 텍스트를 비교했다. 적용은 확인 후 한 번 기록됐고, 사본을 재열어 참조를 비교했으며 한 Undo 뒤 최초 SHA-256과 일치했다. 다른 편집기와 오래된 리비전은 합성 승인 소비에서 거절했다.
