# NR-26 85·86차 Windows 재검수

2026-11-27. 최초 [컴파일 결과](nr-26-batch85-86-initial-windows.md)에서 실패한 N018의 비캡처 콜백과 R10 대역을 교정했다. 격리·일반 전체 타입 검사 모두 종료 0이었다. Windows GNU 오프라인·locked 빌드에서 검사한 소스는 `3cc7cb6bf51074b85f78ba98a06167d6927a85ea`, 트리는 `6741c5d4ecede2664fe30a305a1a95ccfe0e523c`다.

| 검증 범위 | 결과 |
| --- | --- |
| G132 중첩 표 분할 | 동일 폭 중첩 표의 실제 메뉴·두 형식 저장 및 재열기 통과. 기존 불균등 양성과 HWP 4 DIP 거절 대조도 통과. |
| N018·N044 | 표 셀 편집·저장 뒤 새 프로세스의 이력 초기화, 본문 재시작과 오래된 폐기 요청의 새 체크포인트 보존 통과. |
| R05 | 동일 경로 정책 디렉터리 교체와 추가·제거 거절, 정책 디렉터리가 유지될 때 쓰기 허용, 두 형식 실제 보호 원본 저장 통과. |
| A021·A022 | 두 exact 모두 종료 101. `chat_model_win32_test.rs:182`에서 기대 모델 `gpt-4.1-mini` 대신 `None`을 관측했다. 생성·삭제 제안과 문서 적용에는 도달하지 못했다. |
| R10 | 일반 구성 전용 `native_r10_context_boundary` 바이너리의 `r10_context_permission_and_review_lifetime` 1건 통과. |

격리 앱 11건 중 9건과 별도 비GUI 1건이 통과했다. G132·N018 시험과 R05 제품 변경만 통합 대상이다. R10 대역 교정은 A021·A022 제품 후보와 함께 검증 기록으로 보존한다. 실제 계정, 한글, 외부 모델 호출은 실행하지 않았다.

로컬 `build/nr26/preserved-batch85-verification`에 원본과 SHA-256이 같은 로그·목록·결과 96개를 보관했다. `results.json` SHA-256 `476e1083b7a3d85e86d57cbb01350bb3f621e9a27632eb780666a62f01e62fe4`. 개별 정확 필터와 종료 코드 및 stdout/stderr 해시는 `results.json`과 `r10-default/results.json`에 기록했다.
