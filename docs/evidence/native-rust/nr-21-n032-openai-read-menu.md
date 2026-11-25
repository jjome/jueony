# NR-21 N032 정규 선택 본문 읽기 제안

## 11447095 이식

기준 `114470955bfad61f4692f8fa0fd5f70b34280651`, 이식 원본 `fb8d88a8`. 공용 모델 명령 분류 충돌에서 기존 `PageHide`, `HeaderFooterBold`, `DeleteEmptyColumn`을 보존하고 1654의 새 읽기 분기만 추가했다. N031 1700, G086 1702, A024 1653과 인쇄·매크로 경로를 유지한다.

04의 공식 준비 엔진 `2d33cc40da36477e` 256패치와 검증 캐시를 재사용했다. 복사한 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`, 링크에 사용한 기존 RLIB SHA-256은 `4e551c6ae8ba8805064a74eab8f8f3729eb3e00d999d15b7e5d794857b2cf406`이다. 표적 링크는 04 캐시를 읽기 전용으로 사용했고, 일반 Cargo 검사는 그 캐시를 전용 경로로 복사해 실행했다.

이번 경로의 스크립트와 로그는 `build/rhwp-wrap/n045-app/n032-menu-integrated`에 있다. 아래 최초 후보의 표적에 `--ignored native_local_read_loop_uses_the_approved_active_document`와 `win32_menu_ids_match_only_genuine_menu_commands`를 추가했다. 보관한 최초 후보는 별도 기준으로 남는다.

`Test-NativePreparedEngine.ps1`에서 준비본과 04 기준의 패치 256개 및 소스 2,117개가 일치했다. N032 양형식 12개 사례, N031 1700 네이티브 읽기, 메뉴 ID 매핑, R10 타입·수명 및 G086 반복 후보 표적이 통과했다. 새 후보가 기존 메뉴 번호를 변경하지 않았음을 등록 diff에서 대조했다. 운영 키와 공급자는 사용하지 않았다.

일반 Windows GNU `cargo check --offline --locked -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native`도 통과했다. 일반 검사 로그는 `cargo-check.log`, 엔진 검증은 `engine.log`, 네이티브 결과는 각 표적 이름의 `.log`와 `g086.log`에 있다.

## 최초 후보

기준 `4fbd861723c3acc890572348ffdd9d633e4a2b46`. 예약된 1654는 **OpenAI 선택 본문 읽기 제안…**으로 연결했다. N031의 로컬 읽기 메뉴 1700은 기존 경로를 유지한다. N032는 일반 본문 한 문단의 선택에 대해서만 로컬 읽기 허가, 고정 OpenAI 모델, 별도 전송 확인과 N045를 요구한다. 요청은 선택 본문과 정해진 읽기 지시만 전달한다. 응답은 일반 텍스트 창에 표시하며 도구·편집·기록 저장을 연결하지 않는다.

작업 스레드가 응답을 기다리는 동안 창은 기존 취소 기능을 사용한다. 탭·편집기·리비전·선택이 달라지면 전송 경계 또는 완료 처리에서 중단한다. 첫 503은 N032 분류 계약에 따라 별도 재계획 확인을 표시한다. 확인한 경우에만 같은 범위에서 독립 전송 확인과 N045 검사를 다시 거친다. 두 번째 오류는 종료되며 자동 재호출은 없다.

정식 255패치 엔진 `14adbbf83c779371` 캐시와 Rust 1.93.1 Windows GNU를 쓴다. 폐기용 HWP/HWPX·프로필, 합성 키와 localhost WinHTTP만 사용한다. 실제 공급자에는 접속하지 않았다. 재현 스크립트와 로그는 `build/rhwp-wrap/n045-app/n032-menu`에 있다.

```powershell
& $testBinary --ignored n032_regular_menu_reads_and_replans_without_document_edits --nocapture --test-threads=1
& $r10Binary --exact r10_context_permission_and_review_lifetime --nocapture --test-threads=1
cargo check --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
```

일반 오프라인 검사, R10, 전체 메뉴 ID 매핑과 HWP/HWPX 각 6개 Win32 시나리오가 통과했다. 정상 재계획은 첫 요청과 같은 본문만 전송해 텍스트 결과를 표시했다. 두 번째 503, 재계획 거절, N045 재검사 거절, 대기 중 취소와 선택 변경에서는 결과 적용과 문서 이력이 없었다. 최종 로그는 `menu-final.log`, `r10-final.log`, `ids.log`, `cargo-check.log`에 있다.
