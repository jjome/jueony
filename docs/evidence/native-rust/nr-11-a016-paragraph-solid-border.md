# NR-11 A016 기본 실선 문단 테두리

기준은 `0a5d7f17e5b00144a59416a6da8330eccc7bb7d8`다. 편집 메뉴 **문단 실선 테두리**(`1613`)에서 한 일반 본문 문단의 네 면에 동일한 0.6 mm 실선과 `#RRGGBB` 색을 적용한다. 기존 단색 채우기와 공유 BorderFill은 보존한다. 서로 다른 변, 점선·복합 테두리, 그림·무늬·그라데이션, 연결된 이웃과 셀은 지원 범위 밖이다. G120은 모달이 열린 사이에 대상이 바뀌면 적용을 거절한다.

고정 엔진의 본문 열 렌더 트리에서 실선 사각형과 해당 채우기를 가져온다. Win32 Direct2D에서 채우기와 실선 픽셀을 따로 읽어 적용·Undo·재열기를 대조한다.

## 재현

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib paragraph_solid -- --nocapture
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_paragraph_solid_border_preserves native_paragraph_solid_fill_preserves native_formatting_dialogs_reject_stale_targets win32_menu_ids_match --nocapture --test-threads=1
```

래퍼 2건과 실제 Win32 창 4건이 통과했다. HWP와 HWPX에서 실선 적용 후 저장·재열기, 대상 선택과 스타일 ID, 일곱 언어 슬롯의 글꼴 ID, 이웃 문단, 공유 리소스를 확인했다. 취소와 오래된 선택 대상은 이력을 만들지 않았고, 한 번의 Undo로 기존 단색 채우기를 유지한 채 실선이 사라졌다. 렌더 데이터의 색과 채우기 내부 픽셀은 정확히 대조했다. 실선 가장자리 픽셀은 Direct2D 안티앨리어싱을 고려해 RGB 거리 허용치를 적용했다.

고정 엔진 준비 매니페스트는 `baseCommit` `1a76570e833917d15817415a53c09ad61ab3203f`와 `sourceId` `51a97fdb577378f1`이다. 로그는 `build/rhwp-wrap/paragraph-solid-border-wrapper.log`와 `build/rhwp-wrap/paragraph-solid-border-win32.log`에 있다. 네이티브 Agent 연결과 인쇄·한컴 앱 직접 비교는 별도 범위다.
