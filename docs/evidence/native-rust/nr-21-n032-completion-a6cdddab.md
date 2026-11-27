# NR-21 N032 완료 기준 대조

기준 `a6cdddabcbc8e76c54685e5c73b8e5081a0b45a9`.

| 경계 | 최신 소스와 실행 근거 |
| --- | --- |
| HTTP 503 읽기 재계획 | 읽기 대상과 승인 세대가 유지될 때 별도 승인으로 한 번만 재계획한다. 두 번째 503, 취소와 대상 변경은 정규 읽기 표적이 다룬다. [56차 결과](nr-26-batch56-windows.md) |
| 편집 적용 뒤 기록 busy·취소·중복 | `ModelSession::finish_current`와 편집 승인은 슬롯을 소비한다. 요약 승인은 별도로 재검증하며 저장 실패는 이미 적용한 편집을 되돌리거나 재전송하지 않는다. 54차 busy 통과, 55차 기존 안내 회귀, 56차 기존·busy·읽기 및 저장소 대조 통과를 각각 확인했다. [54차](nr-26-batch54-windows.md), [55차](nr-26-batch55-windows.md), [56차](nr-26-batch56-windows.md) |
| 게시 결과 미확정 및 명시 재열기 | 파일 바인딩은 게시 후 확인 실패를 기억해서 같은 바인딩의 저장을 거절한다. 명시 재열기는 현재 파일로 새 바인딩을 만든다. N032 실제 오류창은 39차 양형식 근거가 있으며, 57~58차 N044는 미확인 저장 및 재시작 복구의 별도 대조다. [39차](nr-26-batch39-windows-verification.md), [57차](nr-26-batch57-windows.md), [58차](nr-26-batch58-windows.md) |
| R10 호출 전후 모델 결속 | `spawn_with`의 동의 확인과 공용 텍스트·읽기 제안의 모델 선택 대조가 최신 코드에 있다. 둘 다 57차 합성 포트 실행을 통과했다. [57차](nr-26-batch57-windows.md) |

남은 검증은 **동명·동본문 파일과 충돌한 초안을 새 경로에 명시적으로 저장하고 재열어 확인한 뒤** 최초 모델 완료 신호가 다시 도착하는 경우다. 기존 표적은 명시 저장 전까지 완료 신호를 재전달했다. 새 단언은 저장 성공 뒤에도 같은 탭·리비전·저장 상태, 합성 원본과 저장 사본, 편집 검토 1회, localhost 후속 연결 0건 및 단일 Undo를 검사한다. 이 시료에서 동본문 대상 충돌과 실제 저장 후 readback 실패는 별도 경로다. 제품 수정은 없다.

```powershell
& $testExe --exact window::window_model_agent_test::window_a001_model_test::a001_openai_menu_sends_only_approved_prompt_and_opens_an_approved_new_tab --include-ignored --nocapture --test-threads=1
```

격리 바이너리 기능은 `native-isolated-desktop-tests,model-loopback-tests`이다. `git diff --check`는 통과했다. 새 단언은 #17과 순서를 분리해 컴파일·실행하지 않았다.
