# 업무 상태 저장소 검증

## 자기 계약과 사용 계약

임시 폴더를 사용해 업무와 채팅의 이름·활성 위치·메시지 기록을 다시 연다. 한국어 및 이모지, 잘못된 교차 업무 식별자, 충돌과 손상, 스키마, 파일 크기 한계를 검사한다. [저장소 테스트](../../src/workspaces/store_tests.rs)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 잠긴 파일의 이전 상태를 보존한다 | Windows에서 교체를 막는 공유 모드로 파일을 연다. 저장 실패 전후의 바이트와 캐시를 비교하고, 핸들을 닫은 뒤 재시도한다. | `blocked_windows_publish_preserves_the_original_file_and_cache` |
| 별도 프로세스에서도 쓰기 순서를 지킨다 | 첫 프로세스가 잠금을 잡은 상태에서 두 번째 프로세스를 시작한다. 잠금이 풀린 뒤 새 프로세스가 저장한 상태를 다시 연다. | `lock_prevents_a_concurrent_process_from_publishing_and_releases_after_exit` |
