# NR-21 R10/N032 · 게시 성공을 확인할 수 없는 초안의 저장 재시도

기준 `127f87daf87d02c8475fd7f3779ab98a36c1045f`. 기존 A001/N032 합성 표적의 파일 충돌 회귀에 한 경계를 추가했다. 이미 별도 편집 승인을 통해 열린 초안과 **본문이 동일한** HWP/HWPX를 독립 편집기로 만들어 목적지에 놓는다. 목적지 파일의 존재나 내용 일치는 현재 초안 탭의 게시가 성공했다는 증거가 될 수 없다.

원래 업무 → 다른 합성 업무 → 원래 업무에서 같은 목적지로 세 번 저장을 시도한다. 각 시도는 `TargetExists`로 끝나고, 이미 소비한 완료 타이머를 다시 보내도 초안 탭/개정/본문, 제목 없는 미저장 상태와 승인 횟수 1회가 유지되는지 검사한다. 외부 파일 바이트를 보존하고 모델 요청·검토 슬롯이 다시 열리지 않으며 합성 루프백 리스너에 후속 접속이 도착하지 않아야 한다. 이후 새 경로로 저장하고 재열며, 기존 단일 Undo 검사를 그대로 실행한다. N031 읽기와 G086 생성 반복은 이 경로에 관여하지 않는다. 제품 코드와 기록 형식은 수정하지 않았다.

## 재현

Windows GNU Rust 1.93.1 및 준비 엔진 `2d33cc40da36477e` 256패치. 현재 래퍼와 앱의 격리 메타데이터만 기존 오프라인 캐시에서 생성한다.

```powershell
pwsh -File build/n032-recovery/check.ps1
```

GUI 시험 EXE를 승인된 격리 환경에서 실행할 때는 폐기 프로필을 지정하고 아래 정확 표적을 별도 프로세스에서 실행한다. 새 사례의 출력 표시는 `unverified-target-retry`다.

```powershell
& $testExe --exact window::window_model_agent_test::window_a001_model_test::a001_openai_menu_sends_only_approved_prompt_and_opens_an_approved_new_tab --include-ignored --nocapture --test-threads=1
```

이 작업에서는 새 GUI 링크와 런타임 실행을 시작하지 않았다. 운영 계정, 실제 문서, 외부 모델에 접속하지 않았다.


wrapper, 편집기 라이브러리 및 격리 Win32 시험 메타데이터 검사는 모두 종료 코드 0이었다. 원시 타입 검사 로그 SHA-256은 5982B15E92749E5FA5A1D8351B5DA7AE3C1B98D01038EB9CB0D0647AB92B18CE 이다.
