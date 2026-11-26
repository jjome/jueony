# N007 1849·1850 양형식 시험 프로세스 분리

b0fb02746의 `approved-hwnd/native_openai_n007_last_title_both_formats` 실행은 HWP의 전체 시나리오를 통과했다. 같은 작업 스레드에서 이어진 HWPX는 전송 동의 시나리오에서 모델 모달 관측 `None`으로 종료 코드 101을 반환했다. 실패 지점은 `chat_model_win32_test.rs:130`이며 HWPX 편집·저장 검수에는 도달하지 않았다.

테스트의 첫 형식 종료 시 `Window::drop`이 창을 파괴하고 제품의 `WM_DESTROY`가 그 스레드에 `WM_QUIT`를 게시한다. 이전 시험은 같은 작업 스레드에서 두 형식을 실행했다. 남은 종료 메시지가 다음 모달을 중단시킬 수 있는 경로는 확인했으나 이전 로그에는 큐 상태가 없으므로 원인으로 확정하지 않았다. 새 시험은 기존 격리 하니스의 재실행 동작을 사용해 형식마다 새 프로세스·창·메시지 큐에서 시작한다. 제품 코드와 개별 시나리오의 단언은 그대로다.

다음 배치에서 한 번 링크한 바이너리를 아래 필터별로 별도 호출한다. 각 필터는 명령줄 검색 문자열로 하나의 테스트만 선택한다.

| 메뉴 | HWP | HWPX |
| --- | --- | --- |
| 1849 | `native_openai_n007_last_title_binary` | `native_openai_n007_last_title_xml` |
| 1850 | `native_openai_n007_append_title_binary` | `native_openai_n007_append_title_xml` |

무링크 검사는 `build/n007-1850/check-split.ps1`, 로그는 같은 폴더의 `agent-tests-split-metadata.log`다. 분리된 네 필터의 실행은 다음 배치에서 확인한다.
