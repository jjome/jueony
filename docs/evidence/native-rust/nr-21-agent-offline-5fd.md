# NR-21 · NR-24 작업 10의 구조화 응답 통합 대조

2026-11-24 · 고정 통합 후보 `5fd004ccc5f8425ecdd2b2d16c58bf7ef2b5b049` · 비활성 Win32 데스크톱

제품 미디어 검사 `dc9d08ae`를 포함한 통합 결과에 시험만 추가했다. 앞선 기준 `2162ff69`는 네 공급자 모두 `text/html`에 들어 있는 유효한 교체 JSON을 편집 검토창으로 넘겼다. 이번 시험은 공급자마다 동일 도구 응답을 `application/json; charset=utf-8`과 `text/html`로 각각 전송한다. 전자는 검토창을 열고 하니스가 거절한다. 후자는 확인창을 열기 전에 실패해야 한다. HTTP 503·잘린 JSON과 OpenAI를 제외한 과대 응답도 각각 확인한다. 정상 적용과 Undo는 기존 네 공급자 검사를 재실행한다.

전송 확인을 거절하는 별도 경로에서는 로컬 포트의 미소비, 리스너 무연결, 워커와 적용 메시지 부재 및 채팅·문서 리비전 보존을 확인한다. 이 검증의 서버는 `127.0.0.1`에만 바인딩한다. 사용한 키는 메모리상의 합성 값이다. 실제 제공자, 사용자 키 저장소, 기관 망과의 접속은 이 시험 범위 밖이다.

## 실제 계정과 기관 망의 전제

현재 구현은 선택한 제공자·모델과 전송 승인을 묶고 공식 HTTPS 주소로 직접 연결한다. WinHTTP는 프록시와 자동 리디렉션을 비활성화한다. 대상 Windows 환경에서 지정 호스트의 DNS 해석, 직접 TCP 443 및 신뢰 가능한 TLS 인증서 검증이 가능해야 한다. 기관이 전용 origin이나 강제 프록시를 요구하면 현 구현의 직접 전송 조건과 맞지 않는다. 기관별 DLP나 내용 분류는 이 시험에서 앱이 강제하는 정책으로 간주하지 않는다.

실제 호출은 기관 승인과 사용자의 별도 전송 확인을 전제로 한다. 비민감 사본, 승인된 전송 범위와 비용 한도, 실제 도구 호출이 허용된 정확한 모델 ID가 필요하다. 실제 키는 사용자가 승인된 앱 경로에 입력해야 한다.

| 경로 | 현재 코드가 사용하는 주소·권한 |
| --- | --- |
| OpenAI | `api.openai.com`의 Responses 권한과 도구 지원 모델, 해당 프로젝트의 Bearer 인증 |
| Claude | `api.anthropic.com`의 Messages 권한과 도구 지원 모델, 앱의 Workspace 범위 키와 Anthropic 버전 헤더 |
| Gemini | `generativelanguage.googleapis.com`의 GenerateContent 권한과 함수 호출 지원 모델, 해당 프로젝트의 API 키 |
| HyperCLOVA | `clovastudio.stream.ntruss.com`의 Chat Completions v3 권한과 CLOVA Studio Bearer 키. 구조화 재작성 후보는 HCX-005다. |

공용 제품, 공식 목적지 및 사용자 설정에는 이 독립 검증에서 변경을 가하지 않았다.

## 08:49 로컬 자료 전송 검토 마감

후보 `5fd004cc`의 검증 바이너리에서 합성 XLSX와 DOCX 자료의 메뉴 시험을 각각 비활성 Win32 프로세스로 재실행했다. 승인된 인용은 합성 제공자에 전달됐다. 전송 취소, 활성 채팅 변경, 검토 중 원본 교체 및 잘못된 파일에서는 제공자 작업이 생성되지 않았다. XLSX는 검토 중 모델 변경도 거절했다. 읽기 전후의 파일 바이트를 비교했으며 검토 도중 시험이 교체한 파일의 새 내용도 유지됐다.

`pwsh -File build/rhwp-wrap/offline-5fd-institution.ps1`로 실행했다. 이 스크립트는 기존 `offline-5fd-tests.exe`에서 `--ignored native_excel_reference_dispatch`와 `--ignored native_word_reference_dispatch`를 각각 실행한다. 두 시험은 통과했다. 로그는 `build/rhwp-wrap`에 있다.

| 로그 | SHA-256 |
| --- | --- |
| `offline-5fd-native_excel_reference_dispatch.log` | `12481a285d8c1e456e40e1b0e43c7a0fe8a7b0dd4d935418b9f95e301375a114` |
| `offline-5fd-native_word_reference_dispatch.log` | `e17f9024cc9531812b3ba74fe929d1610e3293aa81fb3da5f7911db13b31913d` |

이 점검의 소프트웨어 완료 범위는 기존 목적지·모델 설정과 명시 승인 경계의 합성 재현이다. PDF 및 혼합 자료는 이 점검에서 재실행하지 않았다. 실제 기관 자료·외부 요청·실계정·기관 DNS, TLS, 방화벽과 DLP는 미실행이다. 외부 검증은 기관이 허용한 Windows 환경, 전송 가능한 승인 사본, 승인된 모델·주소·비용 범위와 해당 API 권한을 가진 사용자가 준비된 뒤 수행한다.

## 재현

독립 표적은 정상 JSON 검토 후 거절 4건, 전송 거절 및 무연결 4건, 비JSON·HTTP 503·잘린 JSON·과대 응답 15건을 통과했다. 같은 바이너리에서 네 제공자의 정상 승인·적용·Undo 검사도 각각 통과했다. 순차 묶음은 기존 메뉴·XLSX·OpenAI·독립 오류 검사 통과 후 Claude에서 실행 상한에 도달했다. Claude·Gemini·HyperCLOVA는 별도 프로세스에서 통과했고, 재개 후 독립 오류 검사와 OpenAI도 별도 프로세스에서 다시 통과했다. 묶음 지연 원인은 확인하지 못했다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `offline-5fd-native_structured_errors_preserve_document_and_approved_chat.log` | `122d1fbeb2544e9d6401113e2609ba9576608cf40009121a7dd479abfe601e05` |
| `offline-5fd-native_openai_rewrite_wire_integration.log` | `c82a331be829dceba01eff9ea6192cbf6695d3d6a8f3e77bb86cefc87437a5ba` |
| `offline-5fd-native_claude_rewrite_winhttp_integration.log` | `1446533a4afef38aaaa0dc070f4a09a79021d8bc3cef72eade89206b4ef0b804` |
| `offline-5fd-native_gemini_rewrite_winhttp_integration.log` | `fd43f3e3675c4e613e8e4bd4cb3974f0401fd1e200be760fecba04c682af141c` |
| `offline-5fd-native_hyperclova_rewrite_winhttp_integration.log` | `ab5d6e4890dec9fa830b62d97aed3d674eeec5790f35e52b4ca5bf3b8f69dbc4` |
| `offline-5fd-win32.log` (묶음 상한 도달) | `aeedc20c8050284456d323b762dafa4c71c7517929f4e519e1c8520c5df3d180` |

`pwsh -File build/rhwp-wrap/offline-5fd-build.ps1`과 같은 스크립트의 `-TestOnly`로 고정 Windows GNU 테스트를 빌드한다. `pwsh -File build/rhwp-wrap/offline-5fd-run.ps1`은 비활성 데스크톱에서 오류 표적, 네 제공자 재작성, 기존 메뉴, XLSX 참고 자료를 순차 실행한다. 오류 표적만 재현하려면 다음 필터를 사용한다.

```powershell
cargo test --offline --locked --jobs 2 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/offline-5fd-target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- --ignored --exact window::window_model_agent_test::window_agent_error_test::native_structured_errors_preserve_document_and_approved_chat --nocapture
```
