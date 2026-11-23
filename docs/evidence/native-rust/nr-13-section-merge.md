# NR-13 · A026 일반 본문 구역 합치기

편집 메뉴의 **이전 구역과 합치기**는 선택 영역이 없는 일반 본문 캐럿이 속한 구역을 바로 앞 구역에 합친다. 앞 구역 용지와 설정을 유지하고 두 경계 문단을 이어 붙인다. 성공하면 캐럿이 접합부에 놓인다. 첫 구역이나 지원 범위 밖의 문단·구역에서는 변경 없이 안내를 표시한다.

`merge_section_boundary(version, right_section)`은 현재 리비전과 0부터 시작하는 오른쪽 구역 번호를 받는다. 성공 시 리비전과 Undo 항목이 하나씩 추가되며 `EditReceipt`는 접합부의 UTF-8 바이트 위치를 반환한다. 가로쓰기 한 단의 일반 본문 구역과 텍스트가 있는 경계 문단을 지원한다.

대조 기준은 `af6a8b3a`와 `3c4c4b83`을 합친 `aa63f3c1`이다. 편집 메뉴에는 쪽 나누기, 구역 나누기(1500), 이전 구역과 합치기(1508)가 이 순서로 이어진다. 글꼴 명령 1501–1507과 기존 암시적 ID를 유지한다. A026과 A028은 각각의 커밋과 호출 경로를 유지한다.

세 구역 테스트 입력은 고정 엔진에서 첫 구역에 명시적 쪽 나누기와 두 본문 문단을 만들고, 둘째 구역에 굵은 글자, 셋째 구역에 인접 본문을 넣어 HWPX로 저장했다. 테스트는 셋째 구역을 가로 용지로 지정하고 두 파일 형식으로 저장한 다음 숨김 Win32 창에서 메뉴 명령을 실행한다.

```powershell
cargo test --offline --locked -j 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-fast --bin jueony-editor-native hidden_win32_section_ -- --test-threads=1
```

두 Win32 테스트가 통과했다. HWP와 HWPX에서 합치기 → Undo → Redo → 같은 경계 나누기 → Undo를 실행했다. 재열기에서 원래 쪽 배치, 앞 구역과 인접 구역의 용지, 기존 명시적 쪽 경계를 확인했다. 메뉴 ID 회귀 테스트도 통과했다. 로그는 `build/rhwp-wrap/nr-13-section-menu-combined.log`와 `build/rhwp-wrap/nr-13-section-menu-combined-ids.log`에 있다.
