# G091 v4 Preview 읽기 연결

기준 `e1215f1b72e100fa6677de0ab4aef1b80f7cea6d`, 공식 255패치 엔진 `14adbbf83c779371`. 검증된 쪽 증거로 해당 쪽 하나를 조판하고 유일한 비회전 직접 글상자의 소유 주소·텍스트·범위 및 같은 쪽의 본문 캐럿을 확인한다. 저장된 선택은 복구 리비전·쪽에 묶는다. 기존 첫·두 번째 쪽 경로와 기본 v3 writer를 유지한다.

격리 Win32에서 합성 HWP·HWPX v4를 실제 판독기로 읽고 세 번째 쪽과 편집 모달 범위를 확인한다. 이동한 같은 주소·텍스트, 해시를 다시 계산한 다른 소유 주소는 문서만 첫 쪽에서 연다. 쪽 바이트만 변조한 기록은 판독이 실패한다. 원본은 바이트를 비교한다.

```powershell
$base = 'window::window_tabs_test::window_table_caption_test'
& $testExe --exact "${base}::draft_text_box_rejects_repaginated_third_page_with_same_owner" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_second_page_text_box_survives_forced_restart" --nocapture --test-threads=1
& $libraryTests --exact recovery_store::tests::legacy_schemas_open_and_retry_beside_integrity_schema_in_both_formats --test-threads=1
```

Rust 1.93.1 GNU와 준비 엔진·의존성 캐시로 표적 하니스를 직접 빌드한다. 라이브러리 호환 검사는 저장소 판독·쓰기 소스가 같은 `dd2b6e79` 작업의 하니스를 재사용했다. 해당 1건은 0.59초에 통과했다.

Win32 하니스 SHA-256 `de9d4e095dbe1ae69e866037d88fa910cecdf292ca4e50d3c76a2518d0eb2e4f`에서 두 표적이 각각 7.12초와 8.83초에 통과했다. 첫 검사 출력의 세 번째 쪽 거절 문구는 기존 v3 분기를 가리킨다. 같은 검사 안의 v4 단언은 정상 입력의 세 번째 쪽 복원과 이동·다른 소유·변조의 거절을 확인한다.
