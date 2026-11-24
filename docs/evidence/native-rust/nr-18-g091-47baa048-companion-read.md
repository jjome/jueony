# G091 v3 문서와 v4 동반 선택 읽기

기준 `47baa048922e73b448acf3af8d35a5b032a16133`, 공식 255패치 엔진 `14adbbf83c779371`. 기존 복구 판독기는 선택이 없는 검증된 v3 문서를 읽은 뒤, 업무 메타데이터와 `workspace-<id>` 디렉터리가 일치할 때만 같은 키의 `.selection-v4`를 읽는다. 동반 레코드의 무결성, 문서 ID·리비전·형식·업무 메타데이터와 본문 SHA-256이 일치해야 한다. 본문 SHA는 동반 payload를 스트리밍해 비교한다. 증거가 없거나 읽기·검증에 실패하면 v3 문서는 선택 없이 반환된다.

기존 Preview 게이트가 기록된 쪽의 단일 지원 Rectangle, 주소·텍스트·범위와 같은 쪽의 본문 캐럿을 확인한다. 고아 파일은 기존 `.snapshot` 열거에 나타나지 않는다. 기본 writer는 v3를 발행한다.

Win32 표적은 폐기 업무에서 v3 본문과 합성 v4 동반 파일을 명시적으로 만든 뒤 작성 PID를 강제 종료하고 별도 복구 확인창을 승인한다. 양형식에서 세 번째 쪽의 소유·캐럿·모달 범위와 원본 SHA-256을 비교한다. 저장소 표적은 동반 발행 실패·손상·업무/리비전/문서/payload 불일치·고아를 기존 v3 읽기와 대조한다.

```powershell
$base = 'window::window_tabs_test::window_table_caption_test'
& $testExe --exact "${base}::explicit_v4_third_page_text_box_survives_forced_restart" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_second_page_text_box_survives_forced_restart" --nocapture --test-threads=1
& $libraryTests --exact recovery_store::tests::optional_v4_companion_never_replaces_v3_document_in_both_formats --test-threads=1
& $libraryTests --exact recovery_store::tests::legacy_schemas_open_and_retry_beside_integrity_schema_in_both_formats --test-threads=1
& $testExe --exact "${base}::draft_text_box_rejects_repaginated_third_page_with_same_owner" --test-threads=1
```

준비 매니페스트의 255개 패치 해시를 대조했다. Rust 1.93.1 GNU와 기존 엔진·의존성 캐시로 표적만 직접 빌드했다. Win32 하니스 SHA-256은 `01e5b72a351fe8a3071fe5c5bbbe347a9a166be6ba41dbf1b0e6172e2e55633f`다. 위 다섯 검사가 각각 3.36초, 8.93초, 0.45초, 0.32초, 7.49초에 통과했다.
