# NR-22 G011 공급자별 참고 자료 요청 조립

기준 `819943c26f2133f98e2b1f33f02ce3d9bff2936a`. Windows GNU, Rust 1.93.1, 기존 준비 rhwp 엔진과 폐기용 프로필을 사용했다.

[기존 G011 완료 기록](../../147-checklist-completion.md#L315)의 다섯 방식은 OpenAI Responses, OpenAI 호환, Claude, Gemini, HyperCLOVA X다. 이 기록은 레거시 전체 문맥의 사용자 자료 필드와 조회 뒤 공급자별 도구 결과를 다룬다. 네이티브 `model_runtime::ProviderId`에는 OpenAI 호환 어댑터가 없다.

[자료 등록 계획](../../features/03-references-and-rag.md)의 G009 버튼·드래그·붙여넣기와 G010 채팅 수명은 별도 입력 계약이다. 네이티브 `reference_selection_dialog`와 `reference_approval`은 업무에 연결한 폴더/파일의 결과나 채팅 임시 자료에서 발췌를 선택하고 검토한다. `SelectedReference`는 네이티브, 임시, PDF, Excel, Word 인용을 구분한다. `ModelReferenceData`에는 승인된 인용의 표시명, 원본 위치, 범위, 본문이 들어간다. 결과 목록은 사용자 선택에 쓰이며 전체 목록을 이 데이터로 직렬화하지 않는다.

| 방식 | 검증 경계 |
| --- | --- |
| OpenAI Responses | [기존 N037 루프백 기록](nr-22-n037-openai-reference-tool-wire.md)을 재사용했다. 이번 검증에서 소켓 시험은 실행하지 않았다. |
| Claude, Gemini, HyperCLOVA X | 실제 텍스트 생성의 요청 조립 함수를 네트워크 없이 호출한다. 실제 엔진으로 합성 HWP/HWPX를 열어 두 검색 결과 중 하나만 승인했다. 가짜 시스템 표식이 든 파일명과 역할·편집 도구를 흉내 낸 발췌가 사용자 메시지의 두 번째 텍스트에만 남는지 확인한다. 첫 텍스트의 질문, 인용 위치와 UTF-8 범위, 미선택 발췌 제외, 단일 사용자 역할과 최상위 시스템·도구 필드 부재를 검사한다. |
| OpenAI 호환 | 레거시 기록으로 범위를 확인했다. 네이티브 요청 조립 경로는 없다. |

제품 JSON을 그대로 유지하면서 송신 직전의 순수 조립 함수만 분리했다. 이 검증의 실행 범위는 네이티브 텍스트 요청 구조와 승인 바인딩이다. 레거시 도구 결과, 모델의 답변, 등록 동작별 Win32 입력 재실행은 범위 밖이다.

Windows 표적 3건 통과, 실패 0건. 공급자 세 경로의 자료 분리, 모델·목적지 바인딩, 원본 변경 뒤 이전 인용 거절을 실행했다. 로컬 로그는 `build/nr22-g011-819943/g011.log`에 보관했다. SHA-256 `e3bf0d111fab83d39cbd069599d219140df059b27672e7e9ad62d284e00b6b7d`.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path build/nr22-n033-c13a/Cargo.toml --target x86_64-pc-windows-gnu --lib -- offline_provider_payloads_keep_reference_text_out_of_role_and_tool_fields stale_edit_like_citation_cannot_supply_reference_data approved_data_rechecks_model_and_official_destination_and_redacts_debug --test-threads=1 --nocapture
```
