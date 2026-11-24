# G091 검수용 v4 발행과 강제 종료 복구

기준 `19c809bdc76e0396182d10ac86b4c2ee29db8c09`, 공식 준비 엔진 `14adbbf83c779371`의 255개 패치. 검수 프로세스가 세 번째 쪽의 직접 글상자를 선택하고 실제 속성 모달에서 값을 바꾼다. 활성 리비전과 선택을 재열기 조판과 대조하는 Preview 포트가 확인한 증거만 사용한다. 이 모드의 명시적 발행은 폐기 프로필에서 기존 v3 레코드에 검증된 쪽을 추가하고 v4로 다시 해시한다. 독립 판독기로 읽어 확인한 뒤 PID를 알리고 대기한다. 운영 writer·메뉴는 그대로 v3 경로를 사용한다.

하니스는 준비된 PID만 강제 종료한 후 별도 Win32 프로세스의 복구 확인창을 승인한다. 세 번째 쪽·소유자·본문 캐럿과 P 모달 범위, 미저장 본문과 원본 SHA-256 보존을 확인한다. 다른 쪽·소유자·변조는 기존 v4 Preview 거절 검사에서 대조한다.

```powershell
$base = 'window::window_tabs_test::window_table_caption_test'
& $testExe --exact "${base}::explicit_v4_third_page_text_box_survives_forced_restart" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_text_box_rejects_repaginated_third_page_with_same_owner" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_second_page_text_box_survives_forced_restart" --nocapture --test-threads=1
& $libraryTests --exact recovery_store::tests::legacy_schemas_open_and_retry_beside_integrity_schema_in_both_formats --test-threads=1
```

고정 엔진과 기존 래퍼·의존성 캐시에서 Rust 1.93.1 GNU로 표적 하니스만 직접 빌드했다. 같은 저장소 포트의 기존 라이브러리 하니스에서 v1~v3 호환이 0.37초에 통과했다.

Win32 하니스 SHA-256 `e4438badb7df4f451978008a11bdc99cb3e1f602bb633afa912bfbe1239ccbda`에서 위 Win32 표적 세 건이 순서대로 5.27초, 9.18초, 11.89초에 통과했다. HWP와 HWPX 모두 강제 종료 뒤 세 번째 쪽의 소유자·캐럿·선택을 복원했고 원본 해시가 일치했다.
