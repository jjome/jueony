# NR-21 R10/G086 실제 실행 요약 저장 확인창 후보

기준 `7e92981e3406671bd3fed7e17ecf90b883886ee1`. 확인창의 두 번째 기본 버튼인 “아니요”를 유지하면서 취소 버튼을 추가했다. Win32의 예/아니요 메시지 상자는 Escape로 닫을 수 없으므로 기존 별도 저장 확인의 플래그를 예/아니요/취소로 바꿨다. 저장 진입점은 기존대로 `IDYES`만 승인으로 처리한다.

새 표적은 기존 G086 메뉴·편집 승인·합성 localhost WinHTTP 하니스를 사용한다. 기록 확인 결과의 시험 콜백은 설치하지 않는다. 실제 소유 팝업의 정확한 제목 “실행 요약 저장”과 `DM_GETDEFID`의 기본 `IDNO`를 확인한다. 양형식에서 다음 네 경우를 검사한다.

- 편집을 취소한 뒤 열린 저장 확인에 Escape를 입력하면 기록이 생기지 않는다.
- 수렴한 후보를 적용한 뒤 기본 버튼을 Enter로 누르면 기록이 생기지 않는다.
- 정상 적용 이후 `WM_COMMAND/IDYES`를 보내면 한 건이 저장된다. 업무를 다시 열어 완료·편집 적용·요청 수를 대조하고, 중복 완료/적용 메시지에서도 한 건만 유지하는지 확인한다.
- 저장 확인을 열어 둔 채 폐기 업무 저장소에서 A→B→A로 실제 전환한 뒤 `IDYES`를 보내면 기존 승인이 무효가 되어 기록이 생기지 않는다. 업무 관리 대화상자의 입력 조작은 이 표적에 포함하지 않는다.

## 정확 표적

```powershell
& $testExe --exact window::window_model_agent_test::window_agent_candidates_test::wire_test::native_agent_candidate_activity_save_dialog --include-ignored --nocapture --test-threads=1
```

기존 준비 엔진·Windows GNU 오프라인 캐시에서 `native-isolated-desktop-tests,model-loopback-tests` 시험 앱을 준비한 뒤 폐기 프로필, 비활성 데스크톱, 별도 프로세스와 유한한 프로세스 타임아웃으로 실행한다. #05 오버레이 컴파일이 진행 중이라 이 후보에서는 새 컴파일·링크 및 런타임을 시작하지 않았다. 소스 대조 및 `git diff --check`만 수행했다. 실제 계정, 외부 모델, 실사용 프로필을 사용하지 않았다.
