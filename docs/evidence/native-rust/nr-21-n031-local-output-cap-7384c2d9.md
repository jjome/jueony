# NR-21 N031 · 요청 횟수와 출력 상한

기준 `7384c2d9726e130f3ec7f6c8abb50b665b6bb82b`.

| 경계 | 소스에서 확인한 상한 |
| --- | --- |
| 네 운영 어댑터 | 일반 텍스트·참고 응답 요청은 `model_runtime/{openai,anthropic,gemini,hyperclova}.rs`에서 2,048을 각각 `max_output_tokens`, `max_tokens`, `generationConfig.maxOutputTokens`, 모델별 `maxTokens` 또는 `maxCompletionTokens`로 전달한다. |
| Win32 관찰 | 메뉴 1844는 선택 본문과 배치의 로컬 관찰을 한 요청으로 묶는다. 선택 본문은 읽기 승인과 별도 전송 확인을 거친다. 읽기 제안 메뉴는 첫 HTTP 503에서만 같은 선택의 재계획을 제시하며, 별도 재계획 승인과 전송 확인을 다시 요구한다. 이 흐름의 모델 요청은 최대 2회다. |
| 시간과 중단 | `model_job.rs`의 읽기 및 일반 요청은 요청당 60초를 전한다. `RequestBudget`과 `winhttp.rs`는 한 요청에서 남은 시간 및 취소를 검사한다. 요청당 제한이므로 승인 창의 대기 시간을 포함하는 전체 실행 기한은 아니다. |
| 로컬 조회 반복 | `DocumentReadLoop`와 `ApprovedDocumentContext`의 조회 8회와 누적 고유 Unicode 스칼라 4,000은 로컬 실행기 상한이다. Win32의 단일 관찰·읽기 제안이 이 8단계 실행기를 실행하는 것은 아니다. Win32의 선택 승인도 `selection_read.rs`에서 단일 선택 4,000 스칼라를 제한한다. |

별도 127.0.0.1 Chat Completions 어댑터는 요청 출력 상한 필드를 보내지 않았다. 일반 로컬 텍스트, 승인된 참고자료와 로컬 읽기 시드가 공유하는 이 한 직렬화 경계에 `max_tokens: 2048`을 추가했다. 기존 정확 payload 단언을 갱신했다. 이는 요청 상한이며, 호환 서버가 필드를 지원하고 집행하는지 또는 사용량이 어떻게 집계되는지는 별도 범위다.

## 합성 exact 표적

```powershell
& $libTestExe --exact model_runtime::tests::openai_compatible_loopback_binds_port_and_sends_only_approved_references --include-ignored --test-threads=1 --nocapture
& $windowTestExe --exact window::window_model_agent_test::window_local_chat_test::n030_seed_menu_sends_only_active_section_addresses_to_reviewed_loopback --include-ignored --test-threads=1 --nocapture
```

`git diff --check`를 통과했다. Cargo·링크·HWND, 실제 공급자·운영 계정·과금·가격표는 확인하지 않았다.
