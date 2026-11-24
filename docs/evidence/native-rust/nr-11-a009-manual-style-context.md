# NR-11 A009 수동 스타일 이름 변경 확인

기준 `f2734e6de57a2dc97aa5427df538c9be3c9c6331`, 준비 엔진 `51a97fdb577378f1`(254패치). 기존 **문단 스타일 이름 변경** 메뉴의 이름 입력 창에 현재 표시 이름과 정의 ID, 다음 스타일의 이름과 ID를 표시한다. 사용자는 아래 입력칸에 새 이름을 넣고 확인하거나 취소한다. 저장된 정의를 수정하므로 그 정의를 공유하는 문단의 스타일 연결은 유지된다. 기존 G120 대상 검사와 이름 검증을 재사용한다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_paragraph_style_rename a009_synthetic_style_rename --nocapture --test-threads=1
```

로그는 `build/rhwp-wrap/a009-manual.log`다. 실제 한컴 한글 2024, 외부 제공자 및 정규 AI 승인 경로는 검사 범위 밖이다.

기준의 `UserStyleShortcuts`와 `ReadSelection`이 1637을 중복 사용해 원형 빌드는 E0081로 중단된다. 표적 검사는 격리 작업 트리에서만 `ReadSelection`과 그 메뉴 ID 검사값을 1700으로 임시 바꿔 빌드하고 원본 파일을 복원하는 방식으로 진행했다. 통합 빌드에는 메뉴 ID 조정이 선행되어야 한다.

**2건 통과.** HWP·HWPX에서 수동 메뉴의 실제 표시 텍스트, 취소, 중복 이름 및 선택·파일·활성 탭 변경 거절, 정상 적용의 한 단계 Undo/Redo와 사본 재열기를 확인했다. 합성 Agent 승인 모달 회귀도 통과했다.
