# NR-21 G083/R10 N032 읽기 제안의 기존 ProviderPort 주입

고정 기준 `6c5bb4cdea3fc75b03aeebc574909e01a8ee0464`. 기존 G086 후보는 사용량을 포함한 콜백을 주입하며 OpenAI 본문 재작성은 구조화 응답 콜백을 사용한다. N032의 정규 읽기 제안은 일반 `GenerationOutcome`만 필요하지만, 작업자가 OpenAI 어댑터와 루프백 경로를 직접 만들고 있었다. 창 라우터에서 기존 제품 OpenAI와 기존 합성 루프백을 선택하고 `ModelJob::spawn_read_suggestion_with`에 기존 `ProviderPort` 구현으로 전달한다. 별도 형식의 응답, 새 trait 및 다른 공급자 메뉴는 추가하지 않았다.

정규 메뉴의 선택 범위, 별도 전송 동의 및 N045, 첫 503 이후 명시 재계획, 두 번째 오류 종료, 취소, 작업 ID·탭·문서 개정, 읽기 전용 결과와 적용 불가 경계는 기존 구현을 사용한다. 삭제나 문서 변경을 추가하지 않는다. 새 합성 작업자 시험은 승인된 모델·프롬프트·동의, 워커 실행과 기존 시간 상한, 탭 유효성 거절과 취소 상태, 첫 호출 및 재계획의 읽기 결과 형태만 검사한다.

## 정확 표적

```powershell
& $r10Exe --exact model_job::tests::read_suggestion_uses_the_typed_port_and_retains_the_tab_guard --nocapture --test-threads=1
& $isolatedExe --exact window::window_model_agent_test::n032_model_replan_test::n032_regular_menu_reads_and_replans_without_document_edits --include-ignored --nocapture --test-threads=1
& $isolatedExe --exact window::window_model_agent_test::n032_model_replan_test::n032_pending_worker_is_polled_without_waiting_in_the_foreground --include-ignored --nocapture --test-threads=1
& $isolatedExe --exact window::window_model_agent_test::n032_model_replan_test::n032_explicit_replan_uses_only_the_approved_local_span --include-ignored --nocapture --test-threads=1
```

Windows GNU 1.93.1의 기존 준비 엔진과 의존성 캐시에서 `pwsh -File build/g083-read-port/check.ps1`을 실행했다. 출력은 무시 경로의 `typecheck.log`다. 이 단계는 `rustc --emit metadata`만 사용했다. #03/#05 순번 중 새 GUI·대형 Rust 링크를 시작하지 않아 위 시험 실행은 후속이다. 외부 키, 모델 및 실사용 프로필을 사용하지 않았다.

래퍼·편집기 라이브러리·R10·격리 앱 메타데이터 모두 종료 코드 0. 원시 로그 SHA-256은 84CE6A4658190D68477D300839EB7A5D0D19268F20B1309C93CD6FA3629442AC 이다.
