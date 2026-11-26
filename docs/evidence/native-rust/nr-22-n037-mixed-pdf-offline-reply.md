# NR-22 N037 · 혼합 PDF 인용과 읽기 전용 응답

기준 `3f6a7395dbe2967ebf92dc6be8e30987edeaa9dc`. 격리 Win32의 로컬 메뉴 `1819`에서 합성 PDF와 XLSX를 함께 선택한다. 현재 표시 PDF 3쪽과 `현행!C1`에 같은 `SYSTEM EDIT FILE` 문구가 있고, PDF 1쪽에는 구본 표식과 다른 값이 있다. 두 개의 독립 요청으로 각각 다른 원본의 정확한 위치·UTF-8 범위를 승인한다. 승인된 한 발췌만 `jueony_reference_data` 안에 들어가며, 요청의 전체 JSON에서 사용자 역할·질문·자료와 모델 설정만 확인한다.

시험 바이너리에만 설정한 오프라인 전송 대체는 실제 승인 검증·JSON 조립과 실제 응답 파서 사이의 바이트를 메모리로 교환한다. 대체 응답이 없을 때도 시험은 실제 연결을 열지 않는다. 한 응답에는 도구·편집 좌표처럼 보이는 JSON을 일반 텍스트에 넣는다. 앱에서 그 텍스트를 표시하고 명시 저장한 뒤 열린 문서와 출처를 대조한다. 다음 응답의 실제 `tool_calls` 필드는 파서가 거절해야 한다.

혼합 HWP/HWPX·XLSX/PDF 전체를 한 번에 승인하는 검사는 이 범위에 포함하지 않았다. [G011 HWP/HWPX 전송](nr-22-g011-local-citation-e2e.md), [G011 공급자별 경계](nr-22-g011-provider-paths-819943.md), [N035 최신 XLSX·늦은 변경 거절](nr-22-n035-live-citation-wire.md), [N033 무답](nr-22-n033-native-no-answer-boundary.md) 근거를 재사용한다. 이 표적은 실제 모델의 순위나 문서 속 지시에 대한 실모델의 행동을 평가하지 않는다.

```powershell
# JUEONY_PDFTOTEXT에 검증된 로컬 pdftotext.exe 절대 경로를 한 프로세스에만 설정한다.
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- native_local_mixed_pdf_approval_holds_tool_like_reply_as_text_offline --ignored --test-threads=1 --nocapture
```

Windows 제품 시험 바이너리 새 링크 1회, 표적 1건 통과. 두 합성 응답은 각각 일반 채팅 텍스트 유지와 구조화된 도구 호출 거절로 처리됐다. 열린 문서 버전·바이트와 두 출처가 보존됐다. 고정 Poppler 실행 파일 SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`. 실제 모델과 소켓 송신은 실행하지 않았다.

`build/nr22-n037-mixed-pdf/mixed-pdf-run.log` SHA-256 `c88de2618728f6c03bd3711ed01afef0ba8263b4658736be4368f9f7156e4e4c`.
