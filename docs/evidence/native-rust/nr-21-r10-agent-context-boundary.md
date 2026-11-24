# NR-21 R10 Agent 실행과 컨텍스트 조립 경계

기준은 `8b06b046`이다. 제품 소스와 앱 모듈 등록은 유지했다. Windows 통합 시험은 기존 앱의 `reference_approval`, `model_job`, `model_session`, `agent_review` 모듈을 독립 시험 크레이트에서 직접 불러온다. OpenAI 본문 도구의 실제 JSON 조립 코드에는 메모리 콜백을 넣고, 참조 작업에는 메모리 구현의 `ProviderPort`를 전달한다. 실제 네트워크, 키 저장소, 사용자 파일과 프로필은 사용하지 않는다.

## 소유 경계

| 지점 | 소유와 이관 조건 |
| --- | --- |
| `WindowState::start_model_request` | 선택 본문·업무 바인딩·선택 참고 자료는 UI 검토 준비에 남는다. 전송 확인이 취소되면 일찍 반환한다. 별도 참고 검토의 승인과 재검증, 업무 모델 확인 후 `ModelSession::start`에서만 워커를 띄운다. |
| `reference_approval::review_native` | 검토 전후 프로필·활성 업무·업무 리비전·연결 문서 SHA-256을 재확인한다. 승인 토큰을 소비해 선택 인용만 작업 데이터로 바꾼다. 경로, 프로필, 업무 저장소, 색인 객체는 워커 인수에 포함되지 않는다. 승인된 인용의 표시 레이블은 별도 인용 계약에 따라 전달 가능하다. |
| `ModelJob` 및 provider 조립 | 워커 인수는 모델, 검토한 프롬프트, 그 모델의 동의, 필요한 경우 승인한 참고 데이터다. 본문 요청에 편집 세션, 파일 경로, 미선택 문단을 전달하지 않는다. provider 요청 조립은 같은 모델의 동의를 검사한 뒤에만 전송 콜백을 호출한다. |
| `ModelSession` 및 `WindowAgentReview` | 문서 변경 후보는 별도 로컬 상태다. 종료한 작업은 슬롯에서 먼저 꺼낸다. 검토 취소는 후보 슬롯을 비우고, 적용은 확인된 ID를 한 번 소비한다. 편집 대상은 원래 문서 인스턴스, 문서 버전, 선택한 범위에 결합한다. |

이 감사의 전송 경계는 provider 호출 시점이다. 현재 앱은 전송 검토 전에 로컬 참고 후보를 준비하며, 모델 UI 설정을 위해 저장 자격증명을 조회할 수 있다. 검수에서 해당 Windows 동작을 호출하지 않았다. UI의 준비 작업과 작업 시작을 한 타입으로 강제하려면, 승인된 모델과 참고 자료 재검증을 완료한 입력에만 `ModelSession::start`를 노출하는 별도 변경을 검토할 수 있다. 이번 근거를 위해 제품을 변경하지 않았다.

## 재현

검증된 준비 엔진과 Windows GNU Rust 1.93.1, LLVM-MinGW를 사용한다. 오프라인 Cargo 홈·TEMP·TMP는 격리 작업 경로를 사용한다. 기본 기능에서 실행한다. 이 시험은 비활성 데스크톱 기능에 의존하지 않는다.

```powershell
cargo test --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --test native_r10_context_boundary -- --exact r10_context_permission_and_review_lifetime --nocapture
```

파일은 합성 HWPX다. 결과에는 전송 승인 없음·다른 모델 승인, 참고 인용 거절·변경, 시작 오류, 전송 오류, 응답 해석 오류, 변경 검토 거절, 확인 후 적용 오류가 포함된다. 합성 참조 작업의 주입 포트는 승인 데이터가 전달됐는지만 관측한다. 참조가 포함된 실제 provider HTTP JSON이나 다른 provider의 포맷을 이 시험에서 검사하지 않는다. Windows UI 클릭, 기관 정책, 원격 자격증명과 서비스도 미검증이다.

## 실행 결과

고정 기준의 Windows 오프라인 통합 시험 명령이 종료 코드 0을 반환했다. `1 passed; 0 failed; 29 filtered out`이었다. 모델 동의 없음·불일치는 전송 콜백을 0회 호출했다. 참고 파일 변경과 업무 상태 변경은 승인 데이터를 만들기 전에 거절됐다. 승인된 참조가 주입 포트에 전달됐고, 본문 도구 JSON에는 승인한 범위만 포함됐다. 시작 오류, 전송 오류, 해석 오류, 검토 취소, 확인 후 적용 오류 뒤에는 대기 요청이나 검토 슬롯이 남지 않았다. 각 실패 뒤 원본 바이트·본문·Undo 상태가 동일했다.

로그는 `build/g124/r10-boundary-final.log`에 있다. SHA-256은 `98958f1c87dc47d2184da2eec3754e036d7d28a27116c81363558d28e6a93961`이다.
