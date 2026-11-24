# NR-25/26 f3117723 설치본 AI 제안 검수 준비

작업 17 · 2026-11-25 · 정규 패키지 인계 대기

제품 소스 `f3117723f4c617c7d1a0ee07ea64d277ebf84dc4`, 트리 `4fcbd35c7c9e2954c20f3ada1b9bd4b985363f18`의 공개 AI 메뉴를 대조했다. 다음 설치 검수는 감독자가 인계한 정규 패키지의 제품 SHA, 엔진 매니페스트, 패키지 및 세 실행 파일 SHA-256을 먼저 고정한다. 위 소스와 패키지의 실제 기준이 다르면 메뉴와 입력 가드를 다시 대조한다. 이전 `9cfcb7a2` 설치본은 이번 검수에 사용하지 않았다.

| 항목과 정규 AI 메뉴 ID | 폐기 프로필의 로컬 준비 | 응답이 필요한 분리 시험 |
| --- | --- | --- |
| A009 스타일 이름 변경 `1641) | 일반 본문에 실제로 적용된 합성 사용자 스타일과 겹치지 않는 새 이름 | 스타일 참조 및 승인 뒤 이름·ID, 저장·재열기와 Undo |
| A033 열 너비 변경 `1642) | 병합 없는 호환 표의 셀 문자 캐럿과 `44.097 mm` 시험 입력 | 너비 도구 값·경계, 승인 뒤 표 구조와 Undo |
| A035 아래에 빈 행 추가 `1645) | 지원되는 합성 표와 행 삽입 기준 셀의 문자 캐럿 | 도구 슬롯/주소 거절과 승인 뒤 행·원본·Undo |
| A045 한 줄 바탕쪽 `1643), A046 삭제 `1644) | 일반 본문 구역. A045는 기존과 다른 합성 한 줄, A046은 삭제 가능한 한 줄 바탕쪽이 이미 있는 사본 | 지정/삭제 도구 구분, 보호된 바탕쪽, 승인 뒤 변경·저장·Undo |
| G086 선택 본문 후보 비교 `1702) | 한 본문 문단의 합성 문자열 선택 | 합성 후보 응답·중복/오래된 선택 거절, 비교 창, 최종 편집 승인·취소 |

정규판에서는 `Verify-NativeInstalledBookmarkMenu.ps1 -AgentProposalMenus`로 공개 라벨·ID·AI 상위 메뉴를 대조한다. 기능별로 `Verify-NativeInstalledPreviews.ps1 -Probe Candidate -ConsentMenu <ID>`에 같은 설치본과 별도 폐기 Known Folder를 지정한다. 신규 경로는 `-ConsentDocument`로 합성 사본을 명시하며, 필요하면 `-ConsentSelection` 또는 `-ConsentCellPoint <x,y>`를 지정한다. 셀 좌표는 쪽 기준 DIP로 실제 대상 셀을 가리켜야 한다. HWP 사본에는 `-Hwp`를 붙인다.

정규판은 합성 활성 대화의 `gpt-4.1-mini` 설정과 새 합성 키로 로컬 입력과 N045 외부 전송 동의 창까지 진행한다. 동의 창의 소유자·대상 URL·공개 문구를 확인한 뒤 취소한다. 자격증명 및 응답 창 생성 여부와 원본·업무 보존을 확인한다. 이 실행기의 `Candidate` 경로는 전송 승인을 보내지 않는다.

제공자 응답·도구 검증·최종 편집 적용·저장·Undo는 같은 소스의 별도 `native-isolated-desktop-tests,model-loopback-tests` 바이너리에서만 수행한다. 표적은 `native_openai_a009_style_rename_winhttp`, `native_openai_a033_width_release_menu`, `native_openai_a035_simple_row_menu`, `native_openai_a045_master_line_menu`, `native_openai_a046_delete_master_line_menu`, `native_agent_candidate_menu_winhttp_roundtrip`이다. 별도 시험 결과는 정규 설치판 결과와 구분한다.

소스 ID 6개와 두 PowerShell 실행기의 구문을 확인했다. `build/task17/f3117723/preflight.log` SHA-256은 `986bf4c1e7c0d9d3f56afc56011ae8a1135ce304d533ae307ca058993895b3cf`이다. 새 빌드·정규 설치·모의 제공자 실행·운영 연결은 `NOT_RUN`이다.
