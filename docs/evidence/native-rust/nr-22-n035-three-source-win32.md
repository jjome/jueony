# NR-22 N035 · 세 형식 자동 갱신의 Windows 검증

기준 `76b4855d2286f621f0b7f3645a8976d101acc781`. 채팅의 기존 참고 자료 메뉴에서 폐기 업무에 명시 연결한 HWP·HWPX·XLSX 세 파일을 선택한다. 실제 Win32 검색·선택 창에서 정상 자동 갱신과 동일한 WM_TIMER를 보낸다. 주기 간격 대기 대신 작업자 완료 메시지를 제어하며 파일 읽기와 추출은 제품 작업자를 실행한다.

XLSX 한 건을 같은 길이와 수정 시간으로 바꾸고, 첫 관측의 이전 인용 제거와 두 번째 관측 뒤의 원문 갱신을 비교한다. 두 HWP 계열 원본과 세 결과 행의 순서를 확인한다. 이어 HWP 삭제, 세 파일 22 MiB씩 합계 예산 초과, 원래 크기 복원 뒤 수동 새로고침, 폴더 권한 철회를 검사한다. 모든 과정은 발췌 승인 전에 닫으며 모델 작업자가 시작되지 않아야 한다. HWND 타이머의 1초 이내 반환은 테스트 제어 경계의 어설션이며 제품 지연 시간 분포나 5초 주기의 실측치가 아니다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- native_three_source_auto_refresh_keeps_order_and_recovers_from_budget_stop --ignored --test-threads=1
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- mixed_auto_refresh_reindexes_only_changed_workbook_and_expires_old_results linked_worker_preserves_two_file_order_and_withdraws_only_unverified_source linked_worker_keeps_message_queue_live_and_rejects_stale_completion --test-threads=1
```

제품 바이너리 링크 후 혼합 자동 갱신 HWND 1건, 작업자 회귀 3건, 기존 `native_excel_reference_dispatch`의 다른 채팅 승인 거절 1건이 통과했다. 작업자 회귀에서 보존된 네이티브 인용과 새 XLSX 인용, 동일 바이트 물리 교체, 다른 업무·폴더 재연결과 지연 중 취소를 확인했다. 첫 HWND 실행에서는 도우미가 `WM_COMMAND`에 소유 컨트롤 HWND를 빠뜨려 원본 확인 버튼이 실행되지 않았다. 이를 바로잡은 뒤 처음부터 재실행했다.

형제 파일 재추출 횟수는 별도로 계측하지 않았다. 혼합 작업자 시험은 두 기존 네이티브 인용의 동일성과 교체된 XLSX 인용의 무효화를 검사한다. OS ACL 변경, 설치본의 실제 5초 주기와 앱 재시작은 이번에 실행하지 않았다. 제품 코드는 수정할 필요가 없었다.

- `build/nr22-n035-three-win32/ui-final.log` SHA-256 `d06748d8b80f74fb0bc14756d31388c2f4d4854d328703957213ca4711b8a5fb`
- `build/nr22-n035-three-win32/worker.log` SHA-256 `50d911d50456f52c9cda66a4ba1fc06d3f059dbb6b96aa24391fd5c75ad27dd6`
- `build/nr22-n035-three-win32/chat-scope.log` SHA-256 `43f0ca731fe0a93d73027026e3e24d495f752f9523444b64255ac87e0efa6657`
