# N005 36차 HWPX 4×2 시험 준비 교정

실패 기준 `2a3d582a6`, 교정 분기 기준 `5ec0b6e1b37659a5ebeb6e6b8f0d92e424106c77`. 원래 stdout에는 음성 사례 7개가 모두 기록됐다. 그다음 첫 모델 승인 호출은 `deny`의 `decline_network_review`다. `chat_model_win32_test.rs:182`의 `None`은 모델 요청 창을 관측하지 못했다는 뜻이다. stderr SHA-256 `c29fdd5b4083b1e18e79bf5cbb01d1228d09207ff7741251f2e7a10011d0ede9`, stdout SHA-256 `4bc1d3281917263424aced4cac8c000801f6e974f065da2bc976de7fa0bbaa20`.

기존 HWP 세로 분할 드라이버는 선택 셀을 위 정렬로 준비한다. HWPX의 기존 3행 이하 격자 드라이버는 가운데 정렬 합성 원본을 쓰며, 4×2 제품 사전검사에는 위 정렬이 필요하다. 36차 정규 라이브러리 캐시를 사용한 독립 제품 포트 재현에서 원래 소스 셀은 폭 9000, 높이 12000과 가운데 정렬을 보고했고 공개 분할 호출은 `Unsupported`였다. 같은 소스를 위 정렬만 바꿨을 때 4×2 저장·재열기가 성공했다. `build/n005-batch36-fix/first.log` SHA-256 `82e274254b3c939225c561c995943f7a74330682c558d037542b9d7bb794389d`.

합성 XML에서 첫 셀의 `subList/@vertAlign`만 `TOP`으로 지정하고 이웃 정렬은 보존했다. 분할 후 이웃은 세로 병합 소유자이므로 평면 셀 읽기 API가 `InvalidRange`를 반환함도 독립 재현했다. 이웃 문구 확인은 기존 경계 대조와 재열린 페이지의 텍스트를 사용한다. 수정한 실제 fixture에서 정상 저장·재열기, 11개 소유 셀(분할 조각 8개 및 이웃 3개), 첫 칸 및 이웃 텍스트, 잘못된 폭·높이의 바이트 보존을 독립 실행기에서 확인했다. `pwsh -NoProfile -File build/n005-batch36-fix/check.ps1` 및 `build/n005-batch36-fix/probe.exe` 종료 0. 최종 로그 SHA-256 `23683a55b9930e72ec2365156995e5e7fdd4bc321251f518796c6b41dcae692b`.

정확 HWND 표적은 `window::window_model_agent_test::window_agent_bookmark_test::subdivision_test::wire::native_openai_n005_hwpx_4x2`다. 다음 실행에서는 첫 `deny` 전에 현재 업무·채팅의 합성 모델, 선택한 셀과 저장 사본 사전검사를 따로 확인하며, 각 승인 경로의 진입과 반환 상태를 기록한다. 실행기에서 실제 HWND 모달·승인의 재실행은 수행하지 않았다. 제품의 격자 조건 및 37차 일반화 브랜치는 이번 교정 범위와 분리했다.
