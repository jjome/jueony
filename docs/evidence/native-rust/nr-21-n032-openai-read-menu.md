# NR-21 N032 정규 선택 본문 읽기 제안

기준 `4fbd861723c3acc890572348ffdd9d633e4a2b46`. 예약된 1654는 **OpenAI 선택 본문 읽기 제안…**으로 연결했다. N031의 로컬 읽기 메뉴 1700은 기존 경로를 유지한다. N032는 일반 본문 한 문단의 선택에 대해서만 로컬 읽기 허가, 고정 OpenAI 모델, 별도 전송 확인과 N045를 요구한다. 요청은 선택 본문과 정해진 읽기 지시만 전달한다. 응답은 일반 텍스트 창에 표시하며 도구·편집·기록 저장을 연결하지 않는다.

작업 스레드가 응답을 기다리는 동안 창은 기존 취소 기능을 사용한다. 탭·편집기·리비전·선택이 달라지면 전송 경계 또는 완료 처리에서 중단한다. 첫 503은 N032 분류 계약에 따라 별도 재계획 확인을 표시한다. 확인한 경우에만 같은 범위에서 독립 전송 확인과 N045 검사를 다시 거친다. 두 번째 오류는 종료되며 자동 재호출은 없다.

정식 255패치 엔진 `14adbbf83c779371` 캐시와 Rust 1.93.1 Windows GNU를 쓴다. 폐기용 HWP/HWPX·프로필, 합성 키와 localhost WinHTTP만 사용한다. 실제 공급자에는 접속하지 않았다. 재현 스크립트와 로그는 `build/rhwp-wrap/n045-app/n032-menu`에 있다.

```powershell
& $testBinary --ignored n032_regular_menu_reads_and_replans_without_document_edits --nocapture --test-threads=1
& $r10Binary --exact r10_context_permission_and_review_lifetime --nocapture --test-threads=1
cargo check --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
```

일반 오프라인 검사, R10, 전체 메뉴 ID 매핑과 HWP/HWPX 각 6개 Win32 시나리오가 통과했다. 정상 재계획은 첫 요청과 같은 본문만 전송해 텍스트 결과를 표시했다. 두 번째 503, 재계획 거절, N045 재검사 거절, 대기 중 취소와 선택 변경에서는 결과 적용과 문서 이력이 없었다. 최종 로그는 `menu-final.log`, `r10-final.log`, `ids.log`, `cargo-check.log`에 있다.
