# G091 동반 조판 검증을 작업 스레드로 이동

기준 `ae5153965043717e84077cd0cf07fc1b09d3a2cc`를 기존 제품 후보에 병합했다. 통합 작업 기준은 `dd10a08a9305597636ed0cd5c67d028f91fde0bf`다. 기존 v3 본문 직렬화는 유지한다. UI의 동반 증거 준비는 현재 리비전에서 이미 확인한 쪽·소유자·선택 범위·텍스트 해시만 기록한다. 작업 스레드는 v3 발행 뒤 같은 직렬화 바이트를 한 번 연다. 지정 쪽만 조판하고 단일 지원 Rectangle, 정확한 소유자, 같은 쪽의 본문 캐럿과 텍스트 범위를 확인한 뒤 동반 파일을 발행한다.

동반 발행의 호출 순서는 복구 저장소 잠금에서 업무 파일의 비차단 잠금으로 이어진다. 업무 저장소의 일반 변경은 내부 상태 편집과 자체 파일 발행을 잠금 아래 실행한다. 그 경로에서는 복구 저장소로 들어가는 호출을 찾지 못했다. 다른 문서용 자동 복구는 고정된 활성화 세대를 직접 넘겨 업무 저장소를 다시 열지 않는다.

```powershell
& $storeTests --exact recovery_store::tests::companion_candidate_checks_exact_head_and_activation_under_lock --test-threads=1
$base = 'window::window_tabs_test::window_table_caption_test'
& $testExe --exact "${base}::explicit_v4_third_page_text_box_survives_forced_restart" --nocapture --test-threads=1
& $testExe --exact "${base}::draft_second_page_text_box_survives_forced_restart" --nocapture --test-threads=1
```

255패치 엔진 `14adbbf83c779371`의 해시를 대조하고 기존 의존성 캐시로 Rust 1.93.1 GNU 표적을 순차 빌드했다. 2GiB 가용 메모리 기준을 각 빌드 전에 확인했다. 저장소 계약 0.23초, 정규 Win32 바이너리 링크, 격리 HWP·HWPX의 세 번째 쪽 v4 복구 8.65초와 두 번째 쪽 v3 회귀 8.43초가 통과했다. 두 강제 종료 검사는 원본 SHA-256도 대조했다.
