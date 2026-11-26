# NR-21 R10 G086 후보 공급자 주입

기준 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`. 기존 창 라우터가 제품 OpenAI 또는 격리 시험의 WinHTTP 루프백을 선택해 `ModelJob::spawn_body_candidates_with`에 전달한다. 동일한 포트가 단일 후보 배열 요청과 제한 반복의 개별 응답을 처리한다. 콜백은 승인된 기존 요청, 취소 정보, 해당 회차의 남은 제한 시간을 받고 기존 응답과 공급자 사용량을 돌려준다. 단일 배열 경로의 기존 `ProviderPort::generate`는 같은 어댑터의 `generate_with_usage`에서 사용량을 버리는 구현이었다.

`ModelJob`이 승인된 회차 수·누적 입력 한도·전체 시간·회차별 시간 상한, 일회용 후속 허가, 도중 취소와 대상 변경, 수렴·중복·실패 처리와 메모리 요약을 계속 소유한다. 편집 승인, 최종 한 번 적용, Undo, N045, 모델 및 페이로드, 기록 저장 경로는 변경하지 않았다. 텍스트 `ProviderPort`는 공급자가 보고한 사용량을 돌려주지 않으므로 이번에는 작은 호출 콜백만 사용했다.

## 검사

Windows GNU Rust 1.93.1과 기존 256패치 엔진 `2d33cc40da36477e`를 사용했다. 준비 매니페스트 SHA-256은 `F7B313C66EC97EF58B208DBF281AF11678A204301C2455F8D123234D16AE3539`다. 처음 사용한 이전 래퍼는 현재 `single_section_body_edge`를 제공하지 않아 현 기준의 래퍼로 다시 컴파일했다. 엔진과 의존성 캐시는 읽기 전용으로 사용했다. 검수 명령 JSON과 로그는 작업트리의 `build/g086-port`에 둔다. 큰 GUI 링크, 외부 공급자 연결 및 실키를 사용하지 않았다.

`bounded_candidate_transport_keeps_order_and_stops_on_failure_or_convergence`는 같은 수집 경계에 메모리 콜백을 전달한다. 요청마다 모델·프롬프트·동의 및 시간 상한을 대조하고, 세 응답의 순서, 둘째 오류에서 셋째 억제, 둘째 수렴에서 셋째 억제 및 사용량 상태를 확인한다. 정규 Win32의 적용까지 검증했던 선행 표적은 `native_agent_candidate_menu_bounded_calls`다. [기존 G086 Win32 검증](nr-21-g086-final-review-status.md)

최종 메타데이터 검사는 일반 앱, R10 및 격리·루프백 앱 모두 종료 코드 0이었다. 편집기 라이브러리는 루프백 기능을 포함해 컴파일한 RLIB를 이 세 검사에서 재사용했다. 일반 앱과 R10 진입점에는 시험 기능 플래그를 넣지 않았다. 같은 RLIB로 링크한 GUI 없는 R10 시험 EXE에서 모델 작업 6개, 공용 승인 큐의 취소·한 번 적용과 Undo 1개, R10 권한·검토 수명 1개가 통과했다. 이 기준에서 Win32 G086 메뉴 왕복은 타입만 검사했다.

```powershell
pwsh -File build/g086-port/check.ps1
& build/g086-port/g086-r10.exe model_job:: --nocapture --test-threads=1
& build/g086-port/g086-r10.exe --exact agent_review::tests::interactive_cancel_revokes_queued_apply_and_successful_batch_has_one_undo --nocapture --test-threads=1
& build/g086-port/g086-r10.exe --exact r10_context_permission_and_review_lifetime --nocapture --test-threads=1
```

실행 시 TEMP, TMP, APPDATA, LOCALAPPDATA는 `build/g086-port/scratch`의 폐기 경로를 사용한다. 검수 스크립트는 `035377f54/r10-run-fresh`의 의존성 인자 영수증에 현재 소스 경로와 전용 출력을 지정한다. 원시 로그 SHA-256은 아래와 같다.
- result-final.log EA31C004B77B2E30AB2045176E63CF69E9B4F19C74762275DDA087EA12D852F8
- g086-r10.log 2FB217C3FB7AA3FF662FCCA6669A268DC68E64AA1722AED6CD21A743613693FF
- one-apply.log 5FD63EAB3ED6753B8365AD7540A673FFC9FEB31A6F58CE5644717E472E4BE64B
- r10-boundary.log 7E2D4FC3677AF33F19BD4CACA098971473B54B26B427B4508D27816A402BA489
