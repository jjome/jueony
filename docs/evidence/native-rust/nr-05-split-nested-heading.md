# NR-05 · NR-12 분할 표의 중첩 제목행 선택

main `f3724e78`을 로컬 작업 브랜치에 병합한 `3cc96cbb`를 기준으로 검사한다. `split-nested-heading.hwpx`에는 행 경계에서 두 쪽으로 나뉘는 12행 2열 표가 있다. 두 반복 제목행 가운데 첫 행의 첫 셀에 1행 1열 중첩 표를 배치했다. 검증은 이 픽스처를 HWP와 HWPX로 각각 인코딩한 뒤 Win32 창에서 연다.

원본 중첩 셀의 좌표에는 셀 보기 초점과 Win32 F5 블록이 생긴다. 문자 입력은 기존 중첩 셀 보기의 읽기 전용 계약에 따라 버전을 바꾸지 않는다. 이어지는 쪽에서 고정 엔진은 바깥 제목 텍스트만 반복한다. 원본 중첩 셀에 대응하는 반복 제목행의 좌표로 직접 셀 보기와 편집 포인터를 호출하면 둘 다 선택을 거절한다. 수식 채우기 대상으로도 사용할 수 없다.

같은 쪽의 일반 셀 B11:B12에서는 F5 범위로 `=A11+$A$11` 미리보기까지 진행한다. 이 픽스처에서 승인 적용은 엔진 오류로 원복된다. 버전과 Undo/Redo 이력이 그대로이고, 별도 파일로 저장한 바이트가 입력의 저장 기준 바이트와 일치하며, 재열기 후 원본 중첩 표와 반복 제목이 유지되는지 검사한다. 디스크에 둔 입력 파일 바이트도 비교한다. 수식 적용 성공과 Undo/Redo는 일반 표의 기존 양형식 회귀에서 확인한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 nested_header_copy_rejects_focus_and_rolls_back_continuation_formula formula_fill_menu_flow_previews_references_and_round_trips_both_formats
```

로컬 캐시 실행 경로는 `build/rhwp-wrap/table-spans-cached`다. 준비된 Windows 링커 및 rlib로 빌드한 `win32_split_nested_heading_rollback.exe --include-ignored --test-threads=1`에 위 테스트 이름을 전달해 2건을 통과했다. 결과는 `nested-heading-rollback-win32.log`에 있다. 정수·날짜 채우기 및 메뉴 ID 5건은 `win32_split_nested_heading_rollback.log`, 일반 및 병합 제목행 회귀는 `nested-heading-win32-final.log`에 남겼다. 픽스처 생성 시 바깥 표의 첫 셀에 HTML에서 가져온 중첩 표 문단을 넣고 고정 엔진으로 HWPX를 내보냈다.
