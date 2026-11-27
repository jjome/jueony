# NR-21 G083 · 승인 중 변경된 읽기 제안 전송 정책

기준 `7384c2d9726e130f3ec7f6c8abb50b665b6bb82b`. 정규 N032 읽기 제안은 전송 확인 뒤 기관 정책을 검사했다. 확인 창이 열릴 당시 정책과 같은 버전인지 검사하지 않아, 당시 정책이 달라져도 새 정책이 업로드를 허용하면 그 승인으로 요청이 시작될 수 있었다. 같은 선택 본문을 전송하는 결합 관찰은 이미 정책 지문을 비교한다.

기존 정책 스냅샷을 최초 읽기 제안과 명시 재계획에도 적용한다. 읽기 제안은 전송 확인 뒤 키 저장 분기 전에, 그리고 작업 시작 전에 정책이 같은지 다시 확인한다. 정책이 달라지면 새 확인을 거치기 전에는 전송하지 않는다. 경로와 파일 지문을 비교하며 기존 정책 권한 검사 및 모델·탭·업무 가드를 유지한다.

기존 HWP/HWPX 하니스에서 유효한 합성 정책 파일을 전송 확인 중 다른 바이트로 바꾼다. 두 버전 모두 같은 자료 종류를 허용하므로 일반 권한 검사만으로는 이 케이스를 거절하지 않는다. 새 단언은 교체 안내, localhost 연결 0건, 대기 요청·검토 0건 및 원본·Undo 보존을 검사한다. 기존 정상 흐름과 명시 재계획을 같은 표적으로 확인한다.

```powershell
& $testExe --exact window::window_model_agent_test::n032_model_replan_test::n032_regular_menu_reads_and_replans_without_document_edits --include-ignored --test-threads=1 --nocapture
```

격리 기능은 `native-isolated-desktop-tests,model-loopback-tests`다. `git diff --check`를 통과했다. Cargo·링크·HWND 및 외부 요청은 실행하지 않았다.
