# AI 본문 변경 검토와 승인

이 문서는 [본문 변경 검토 코드](../src/agent_review.rs)에 대응한다. 현재 문서에서 사용자가 고른 본문 한 문단의 범위를 담고, 사용자가 바꿀 문장을 확인한 뒤 기존 편집 명령으로 적용한다. [편집기 파사드](jueony.md) · [모델 연결 계약](model_runtime/mod.md)

## 자기 계약과 사용 계약

- `AgentEditCapture::capture`는 현재 편집기와 문서 버전에서 본문을 읽는다. UTF-8 글자 경계를 검증하고 선택한 원문과 문단 전체 SHA-256을 보관한다.
- `propose`는 모델의 출력을 선택한 범위에 대한 문자 그대로의 바꿀 문장으로 보관한다. 엔진의 한 문단 편집과 같이 제어 문자를 거부한다. `preview`는 버전, 범위와 정확한 전후 문장을 제공한다. 진단 표현에서는 문장과 지문을 가린다.
- 사용자가 확인한 제안만 `approve`로 넘긴다. `apply`에는 캡처할 때 사용한 편집기 인스턴스와 현재 열린 문서의 버전을 전달한다. 승인은 한 번 사용한다. 열린 문서, 버전 또는 문단 내용이 달라지면 적용을 거부한다.

## 로컬 IPR

1. 적용 직전에 원문 범위와 문단 지문을 다시 읽어 비교한다.
2. 기존 `Jueony::replace_text`를 한 번 호출한다. 엔진이 적용을 허용한 경우에만 새 버전과 커서 위치를 반환한다.
3. 전후 값이 같으면 현재 문서 버전을 반환한다. 적용된 변경은 편집기의 실행 취소·다시 실행 한 건에 해당한다. 사용자가 검토를 취소하면 제안을 버린다.

Windows에서 HWP·HWPX를 실제 엔진으로 작성하고 다시 연 뒤 한글, 이모지와 결합 문자를 포함한 선택을 검증한다. 변경 전후, 다시 열기, 실행 취소·다시 실행, 다른 문서·오래된 버전·변경된 문단·표 기준 위치와 제어 문자의 거부를 확인한다.

### 자기 계약과 사용 계약 · N004·A051·A049

N004 병합 주 셀 교체와 A051 비병합 셀 나누기는 [Win32 검토 진입](../src/window_agent_review.rs#L148)에서 각각 제안을 준비한다. A049는 [prepare_join_tables](../src/agent_edit_controller.rs#L97)가 인접 표와 미리 보기 조건을 검증하는 같은 로컬 승인 경계를 사용한다. [전송 정책 검사와 요청 준비](../src/window.rs#L1105)는 공급자 호출의 조건이다. 응답이나 전송 동의는 편집 승인으로 사용되지 않는다.

### 로컬 IPR · 검토 ID와 적용 소비

[confirm_staged_agent_review](../src/window_agent_review.rs#L163)는 변경 전후를 확인하고 포커스를 복원한다. 확인한 검토 ID만 `AGENT_APPLY_MESSAGE`로 예약한다. 닫기·취소 또는 메시지 예약 실패는 검토를 폐기한다. [적용 컨트롤러](../src/agent_edit_controller.rs#L149)는 일치하는 승인만 한 번 꺼내고 현재 미리 보기의 문서·버전·선택 및 대상 조건을 적용 포트에서 재검사한다. 오래되거나 다른 대상을 거절하면 편집 성공 안내와 새 Undo 항목이 생기지 않는다. [N004 검증](../../../docs/evidence/native-rust/nr-21-n004-openai-merged-primary-loopback.md) · [A051 검증](../../../docs/evidence/native-rust/a051-openai-subdivision-loopback.md) · [A049 내부 검토](../../../docs/evidence/native-rust/nr-12-a049-internal-agent-review.md)
