# NR-21 G081 요청 진행과 기록 검수

기준 `b3d0c0a6` · 임시 업무 저장소와 문서 · 비활성 Win32

| 상태 | UI | 보존 및 기록 |
| --- | --- | --- |
| 전송 승인 후 | 제공자 응답 대기 및 단축키 취소 안내 | 재작성 제안은 아직 문서·Undo·채팅에 반영되지 않음 |
| 요청 취소 | 취소 확인 모달, 취소 진행, 최종 취소 상태 | 재작성 승인·적용 메시지와 편집 이력 없음 |
| 미완료·무효 도구·허용 밖 범위 | 해당 오류를 상태줄에 표시 | 편집 승인과 이력 없음 |
| 응답 대기 중 문서 변경 | 문서 변경으로 적용 불가 상태 | 수동 편집과 그 Undo만 유지 |
| 제안 취소 | 적용 취소 상태 | 문서·Undo·채팅 보존 |
| 제안 승인 | 실제 적용 이후에 본문 적용 상태 | 문서 Undo 한 단계, 채팅 기록 없음 |
| 일반 응답 | 읽기 전용 응답 모달과 별도 채팅 저장 확인 | 저장을 승인하면 질문·응답 두 건 기록, 거절하면 기록 없음 |

영속 저장소의 일반 질문·응답 기록과 재작성의 문서 Undo는 서로 다른 경로다. 기준 앱에는 재작성의 별도 영속 실행 로그나 취소·실패 이벤트 원장이 없다. 이 검수는 기존 UI와 저장소 경로만 대상으로 하며 제품 상태나 저장 형식을 추가하지 않는다.

## 재현과 결과

`pwsh -File build/rhwp-wrap/n045-app/build-g081.ps1`로 고정 Windows GNU 엔진을 재사용해 테스트를 빌드하고, `pwsh -File build/rhwp-wrap/n045-app/run-g081.ps1`로 아래 표적을 별도 프로세스에서 실행했다. OpenAI 재작성은 실제 WinHTTP를 localhost에 연결했다. 일반 응답 기록은 합성 제공자와 실제 응답·채팅 저장 모달을 사용했다.

| 표적 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| `--ignored native_openai_rewrite_wire_integration` | 7개 시나리오 통과 | `5edb440ce5a0918d0af1eb291a39dca753cd7406a18b3b9b3f9a0154a1e29998` |
| `--ignored native_response_history_requires_separate_save_confirmation` | 저장 거절·승인 통과 | `072c0357c385a85587251537c857287909eebbd47091a94622c23df51da48d6c` |
| `--ignored native_institution_policy_guards_model_menu_dispatch` | 기존 N045 경계 통과 | `dba4e48dc27d1bcd7bf9ac285009d71e1757cc5c761588bf932723bd08d13e64` |
| `nr23_win32_cell_modal_cancel_approve_and_single_undo` | 기존 표 치환·구역 및 사본 모달 회귀 통과 | `ee80558c89fa7457173e42ba475e87237f30ad4a84d78d00ed2b45ac9e776046` |
| `chat_record::tests::` | 저장소의 기존 승인 채팅 기록 및 오래된 저장 거절 통과 | `91cd469a32b1580a14923b8b37140805034975a3facb12060140ab27365c6bdd` |

로그는 `build/rhwp-wrap/n045-app`의 `g081-{rewrite,history,policy,copy,store}.log`다. 실제 계정, 사용자 프로필·키 저장소, 실제 제공자와 전체 배포 회귀는 미실행이다. G081을 독립 영속 실행 로그까지 요구하는 것으로 해석할 경우 그 제품 기능은 남아 있다.
