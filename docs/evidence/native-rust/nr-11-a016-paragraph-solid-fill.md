# NR-11 A016 문단 단색 배경

기준은 `eb79cc63`이다. 편집 메뉴 **문단 단색 배경**(`1612`)에서 한 일반 본문 문단에 `#RRGGBB` 값을 적용한다. 빈 배경과 무늬 없는 단색 배경을 지원한다. 테두리, 그라데이션·그림·투명도, 연결되어 이웃에 영향을 줄 수 있는 모양, 셀과 두 문단에 걸친 선택, 알 수 없는 저장 레코드는 지원 범위 밖이다.

기존 `BorderFill`을 수정하지 않고 일치하는 정의를 재사용하거나 새 정의를 추가해 대상 문단에만 연결한다. 스타일 ID와 다른 공유 리소스는 보존 검사로 대조한다. 기존 Win32 G120 검사가 바뀐 대상을 거절한다. 엔진이 생성한 본문 열의 색 채우기 사각형을 네이티브 편집 창에서 본문 뒤에 그린다.

## 재현

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib paragraph_solid_fill -- --nocapture
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_paragraph_solid_fill_preserves native_formatting_dialogs_reject_stale_targets native_paragraph_tab_dialog_preserves body_style_menu_applies win32_menu_ids_match --nocapture --test-threads=1
```

래퍼 1건과 Win32 5건이 통과했다. HWP·HWPX에서 취소·잘못된 색·오래된 선택 거절, 역선택 유지, 같은 색 재적용, 실제 Win32 그리기, 그리고 적용·Undo 결과의 저장 후 재열기를 확인했다. 대상 색상, 이웃의 빈 배경과 텍스트, 양쪽 스타일 및 입력 파일 바이트를 대조했다. 래퍼는 공유 정의의 전체 원본과 복합 채우기 거절을 확인했다. 고정 엔진 소스 ID `51a97fdb577378f1`와 패치 254개의 해시를 검증했다.

로그는 `build/rhwp-wrap/paragraph-solid-fill-wrapper.log`와 `build/rhwp-wrap/paragraph-solid-fill-win32.log`에 있다. 네이티브 Agent 공개 명령, 편집 창 외의 경로와 한컴 앱 직접 비교는 별도 범위다.
