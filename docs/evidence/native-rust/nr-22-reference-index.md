# NR-22 업무별 참고 자료 문자열 검색 검증

2026-11-24 · Windows x64 GNU

메모리 검색은 명시한 업무와 자료의 현재 본문·표 원문만 읽는다. HWP·HWPX 재열기 후 본문·표 셀 주소와 정확한 한글·이모지 바이트, 미선택 자료와 다른 업무 제외, 무답을 확인했다. 자료 갱신 실패 뒤 기존 인용을 유지하고, 실제 갱신·제거·인덱스 재생성 후 예전 인용을 거절한다. 최대 결과 이후 추가 여부도 확인했다. Windows 라이브러리 검사 2개가 통과했다. [참고 자료 인덱스](../../../apps/editor-native/.dosa/reference_index.md)

`build/rhwp-wrap/test-editor-reference-index.log` SHA-256은 `385927989aae1bc14f3f30ff95c309a0c22778775db54012d84e0c853757e4d7`다. 대규모 순위·개정 판본과 실제 모델 답변은 후속 범위다.

연결 폴더의 명시적인 상대 경로로 실제 HWP와 HWPX 원본을 읽었다. Windows 업무 검사 9개에서 다른 업무, 잠긴 파일, 미지원 확장자, 빈 파일과 크기 한도를 거절하고 원본을 유지했다. `build/rhwp-wrap/test-editor-linked-document-read.log` SHA-256은 `f6dbd99ecf14340b9abae1fad8c3e3e0da8485d6d1ccf5af2de9edc0fe89afc5`다. [연결된 원본 읽기 계약](../../../apps/editor-native/.dosa/workspaces/linked_folders.md)

**AI → 참고 자료와 AI 요청**은 현재 업무의 연결 폴더에서 한 파일과 한 인용문을 고른 뒤, 사용자가 입력한 질문과 정확한 모델·전송 주소에 대한 동의와 인용문 전송 확인을 각각 받는다. 확인 뒤 업무 버전과 원본 SHA-256을 다시 읽고 상태가 바뀌면 작업을 취소한다. Windows 편집기 회귀 98개 중 별도 상태 변경과 실제 원본 교체가 전송 직전 차단되는 것을 확인했다. `build/rhwp-wrap/test-editor-reference-command.log` SHA-256은 `42254a72b64fafa9ca896f6c2b23e6557155f8ce699d017d530228502e1b642f`다. 공급자 전송은 합성 WinHTTP 루프백으로 검증했고 실제 모델 서비스 계정은 사용하지 않았다. [Windows 인용문 선택](../../../apps/editor-native/.dosa/reference_selection_dialog.md) · [요청 작업](../../../apps/editor-native/.dosa/model_job.md)
