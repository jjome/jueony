# NR-22 N035 · 혼합 참고 자료의 프로세스 재시작

기준 `bce64234814c2c6d2bb094d7b1fc86dfa8feaa89`. 이 표적은 설치 앱의 창 대신 같은 네이티브 제품 테스트 바이너리를 새 Windows 프로세스로 띄운다. 네이티브 앱이 쓰는 `WorkspaceStore`, `NativeSources`와 혼합 `PendingSearch`를 호출하고 작업자 결과를 정상 게시 경계에서 검증한다.

폐기 프로필의 명시 연결 폴더에서 첫 자식 프로세스가 HWP·HWPX·XLSX를 함께 검색하고 정상 종료한다. 이어 XLSX의 크기와 수정 시각을 유지한 채 값을 바꾸고 HWPX를 삭제한다. 같은 프로필을 두 번째 프로세스에서 열면 기존 HWP와 갱신한 XLSX의 실제 셀만 조회돼야 한다. 미선택 HWP와 삭제된 HWPX는 결과에 들어가지 않는다. 발췌 원본 재열기, 프로필 스냅샷 및 남은 자료 바이트 보존, 비활성 업무의 읽기 차단, 연결 철회 뒤 재열기 차단도 검사한다.

테스트 전용 카운터는 네이티브 엔진이 실제로 연 원본 수를 센다. 워크북은 빈 혼합 캐시에서 `ExcelReference::attach_linked`를 호출해 추출을 마친 항목 수를 확인한다. 재시작 시 명시 선택된 현존 원본의 첫 추출을 대조하는 검사이며 디렉터리 전체나 영속 본문을 색인하는 동작은 없다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native -- mixed_reference_service_restart_rebuilds_only_selected_available_sources linked_worker_keeps_message_queue_live_and_rejects_stale_completion linked_read_only_profile_revalidates_after_repeated_searches_and_process_restart --test-threads=1 --nocapture
```

릴리스 영수증 `3316c2aa44e6a1a69fe43b9276b95281185b9062`의 생성 확인 뒤 빌드를 시작했다. 영수증의 256패치 준비 엔진 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`와 Cargo.lock SHA-256 `49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7`를 대조한 뒤 기존 준비 엔진과 오프라인 레지스트리를 전용 작업트리에 복원했다. 앱·래퍼 소스는 위 제품 기준을 사용한다.

실제 Windows 제품 테스트 바이너리 링크와 표적 3건 통과. 첫 자식은 HWP·HWPX 해석 2건과 워크북 신규 첨부 1건, 둘째는 남은 HWP 해석 1건과 갱신 워크북 신규 첨부 1건이다. 두 세션 모두 반복 검색에서는 네이티브 추가 해석 0건과 동일 워크북 인용을 관측했다. 첫 프로세스와 재시작 프로세스는 각각 종료 코드 0이었다. 읽기 전용 네이티브 재시작 및 지연 작업자 취소도 통과했다. 설치본 HWND 재시작과 OS ACL 변경은 이번 범위에서 실행하지 않았다.

`build/nr22-n035-restart/restart.log` SHA-256 `5e4eb5519f545ae821567420bfb7a92e0a3020592aa9c9e9db8f8eceb713a67a`.
