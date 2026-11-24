# NR-21 G086 제한 재호출 후보

기준 `19c809bdc76e0396182d10ac86b4c2ee29db8c09`. 메뉴 1702와 기존 전송 확인, N045, 작업 취소 및 편집 승인 경로를 재사용한다. 새 반복은 비활성 Windows 데스크톱과 WinHTTP 루프백을 켠 시험 빌드에서만 활성화된다. 정규 공급자 연결은 기존 단일 응답 경로를 사용한다.

전송 확인에서 요청 횟수 2회 또는 3회, 누적 입력 12,000 Unicode 문자 및 전체 시간 120초를 고정해서 보여 준다. 사용자가 확인한 고정 지시와 같은 일반 본문 선택만 각 요청에 담는다. 응답·이전 후보·파일 정보는 다음 요청으로 전달하지 않는다. 누적 입력에는 고정 지시를 포함하며, 한도 초과는 네트워크 작업을 만들기 전에 거절한다. 각 요청은 전체 남은 시간과 기존 단일 요청 시간 중 작은 값으로 제한한다. 이 한도는 토큰이나 과금 상한을 뜻하지 않는다.

응답마다 JSON 문자열 후보 하나를 받는다. 취소·형식 오류·빈 후보·중복이 생기면 전체 작업을 종료한다. 편집기 소유·문서 버전·선택 범위는 전송 직전과 결과 검토 직전에 대조한다. 대기 중 문서 변경 후에도 이미 승인한 불변 문자열의 후속 호출이 진행될 수 있으며, 오래된 결과는 비교창을 열거나 적용할 수 없다. 후보를 모두 받은 경우 기존 비교창, 선택 및 독립 편집 승인에서 최종 한 후보만 적용한다.

정식 255패치 엔진 `14adbbf83c779371`의 동일 캐시를 사용했다. 재링크 스크립트와 표적 로그는 `build/rhwp-wrap/n045-app/g086-bounded`에 있다. 합성 키·임시 문서·폐기용 프로필만 사용한다.

```powershell
& $testBinary --ignored native_agent_candidate_menu_bounded_calls --nocapture --test-threads=1
& $testBinary bounded_body_candidate_input_budget_counts_all_rounds --test-threads=1
```

격리 Win32 표적 1건에 HWP/HWPX 각각 8개 시나리오가 통과했다. 전송 미승인·N045 불허는 요청을 만들지 않았다. 두 번째 응답의 중복·형식 오류와 두 번째 응답 대기 중 취소에서 종료했다. 오래된 대상에는 세 응답 뒤에도 비교창이 없었다. 두 후보를 본 뒤 최종 편집을 거절하는 경우와 세 후보 중 하나만 승인하는 경우를 모두 확인했다. 승인 결과를 같은 형식으로 재열었고 Undo 한 번으로 원문을 복구했다. 별도 예산 단위 검사도 2회·3회의 경계값과 Unicode 초과를 통과했다.

- `native_agent_candidate_menu_bounded_calls.log` SHA-256 `90bed29335cb8b3fe2074d90630a3d43529d53ed48e5251227748a2e562346fb`
- `bounded_body_candidate_input_budget_counts_all_rounds.log` SHA-256 `b7f4a99b99c8a18126ccd02ce85e1ce9e2dc87e85ebcbf236ad635ac41b371d7`
- 테스트 기능을 켜지 않은 Windows GNU `cargo check --offline --locked --bin jueony-editor-native`도 통과했다. 로그는 같은 폴더의 `cargo-check.log`다.
