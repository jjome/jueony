# NR-26 30차 Windows 통합 검수

29차 확정 제품 6701e506843ec204cb95d504004ab3754c472dab에 b0335e3cc, a3905ea959d1639726314c9aa87414e4cda0c538, 2f45224de2efde1d5016844fb9a9dac357f55811을 순서대로 충돌 없이 적용했다. 고정 실행 후보 054a3a5cd26241de0b881e972ba64cc4ec9580a9, 트리 5bfec9389badf08a2104ff119c0c5823bc95ee24. 29차 증거 커밋 008675974240adfe688429ec3e0350534f4ae8f5는 별도 ref의 문서 기록이다. 엔진·메뉴·잠금 파일은 29차와 같다. 공식 257 ccf528d99a449241을 재사용했다.

오프라인 Windows GNU 일반·격리 타입, 단일 저메모리 앱 링크 및 --list 종료 0. 링크 시작 가용 물리 2,676,514,816바이트, 커밋 여유 30,878,076,928바이트, 경합 컴파일러 0. 목록 854개 중 정확히 8개를 합성 폐기 프로세스에서 각각 한 번 실행했다. 통과 7, 실패 1, 미등록·시간 초과 0이다.

- G039 직속 각주·머리말·본문의 HWP/HWPX 여섯 표적은 모두 통과했다. 각주 1852 승인 비교, 취소, 교차 탭·늦은 변경 거절, 적용, 한 Undo/Redo, 실제 SaveAs·동형식 재열기와 마커·직접 글자·원본 보존을 확인했다.
- window::history_comparison::tests::approval_submission_history_jumps_to_exact_budget_cell_in_both_formats는 양형식 명명 비교와 2행 2열 이동을 다시 통과했다.
- window::history_comparison::tests::agent_approved_budget_cell_reopens_named_history_and_jumps_in_both_formats의 최초 실패는 chat_model_win32_test.rs:182:5에서 observed None과 expected Some("gpt-4.1-mini")를 비교한 단언이다. 종료 101. 해당 stdout에는 입력 형식이나 더 작은 단계가 출력되지 않았다. 실제 합성 승인 적용 및 이어지는 AI 이력·정확 셀 이동은 미입증이다.

29차 852개와 이후 로그·EXE·합성 입력을 포함한 912개 보존 항목이 전후 일치했다. JUEONY_G039_SYNTHETIC_FIXTURES의 각주·머리말·본문 여섯 파일도 제공 지문을 대조해 각각 읽기 전용 복사했고 실행 뒤 일치했다. 외부 연결, 운영 계정, 정규 설치, 한글 2024, 물리 입출력은 미실행이다.

| build/nr26/batch30 산출물 | SHA-256 |
| --- | --- |
| product.tar | 5b088fb0151db1091924ed088ae73c1fef2e6250f41393f2b444adaa1ef47c34 |
| isolated-app-tests.exe | c9a3518bb54faee9d55ba91c35ff5a307b626500139f70bfe17da54c9041d55e |
| type-regular.log | 2fa790144bab570aad3cf5f7f43e5c5bc941dba108ed89913c4ca2a568bab862 |
| type-isolated.log | 91060efa0fda79fa231ed93e17666330ee6b217fff9d55f34af69167188a9f3b |
| cargo-test.jsonl | 5af4f82b6c450d10bc60599ed28da5b3c8708cd2c2714cd5df6157e9e0ce33bb |
| hwnd-driver.log | 04ed8c38107728fde0f9ea2a7f0751cd04efe6fa22216966b8a3e4a5728ae837 |
| AI 이력 stderr / stdout | 59d8804ca63551e0bc04e3730920983f28463591421f81f3e793fdf11243f70a / 37a8513e08d62c530eda48ab558822093cd1f7bd741c86870dd72b47e1e83b46 |
| preserved-before / after.json | 1b971ad67d3943d0e8d886e9bc6a7ede6cb0152c267b03a3798bfeab1d86aba9 |
| fixture-before / after.json | 5d558cca12d8306e12456980eb3a3b56d92ab71516372bd47c5d79dbea7bdc05 |
