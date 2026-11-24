# NR-11 G120 구역 기본 탭 간격 확인 창

기준은 `c63c4bb2`, 고정 엔진은 `51a97fdb577378f1`이다. 기존 구역 기본 탭 간격 창은 문서 버전과 구역·간격만 비교해 같은 구역 내 선택 이동을 놓쳤다. 일반 서식 창의 대상 검사를 재사용해 편집기 인스턴스, 문서·경로, 선택, 활성 탭, 업무 리비전을 확인한 뒤 기존 구역 설정 포트를 호출한다.

레거시 G120은 문단 모양 창에서 중첩 기본 탭을 자체 변경한 뒤 부모 창에서 문단 모양을 적용할 수 있다. 현재 Native는 구역 기본 탭과 문단 탭을 독립 메뉴에서 열며 부모·자식 창의 승인 흐름이 없다. 대상이 그대로인 구역 기본 탭 편집 자체는 한 단계 이력으로 성공한다. 문단 탭 정의와 구역 반복 간격은 각각의 저장 위치를 유지한다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_section_default_tab_dialog native_formatting_dialogs_reject_stale --nocapture --test-threads=1
```

Windows GNU 도구와 격리 합성 파일·프로필을 사용한다. 로그는 `build/rhwp-wrap/g120-section-tabs.log`다. 레거시 중첩 창과 한컴 한글 직접 비교는 미실행이다.

최종 동일 바이너리 재실행에서 **2건 통과**. 첫 최종 빌드 실행에서 기존 글꼴 팝업 타이머가 한 번 실행되지 않았고 재실행에서는 통과했다. 재실행 로그는 `build/rhwp-wrap/g120-section-tabs-rerun.log`다. HWP·HWPX에서 같은 구역 안 선택 이동 후 거절, 원문·리비전·구역 설정 유지 및 빈 Undo, 정상 확인 후 선택 유지·한 단계 Undo/Redo·저장 재열기·이웃 구역 보존을 확인했다. 기존 글꼴·문단 탭 회귀는 편집기/파일, 활성 탭, 본문 버전, 업무 리비전 변경을 포함한다.
