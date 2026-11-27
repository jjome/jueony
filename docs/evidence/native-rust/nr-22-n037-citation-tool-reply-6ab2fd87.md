# NR-22 N037 · 인용 편집의 범위 밖 도구 응답

기준 `6ab2fd87b67279acc84041e473388c3934278ca2`. 일반 참고 답변 메뉴는 편집 대상을 생성하지 않는다. 인용 기반 본문 편집 메뉴는 이미 선택된 한 범위와 출처 증명을 결속한다. 전송 승인에서 업무·연결·원본·인용 위치를 확인하고, 응답 후 별도 편집 승인 및 적용 단계에서 대상과 출처를 재검증한다. 일반 텍스트 요청에 도구 선언은 없으며, 텍스트와 함수 호출이 섞인 응답은 전체를 거절한다. 자유 텍스트는 사용자가 고른 범위의 교체 후보로 표시될 수 있다. 실제 모델이 발췌의 문장에 의미상 영향을 받는지는 이 계약으로 판정할 수 없다.

기존 합성 Win32 HWP/HWPX 본문 인용 편집 시료에 지시문처럼 보이는 슬롯 표식을 넣었다. localhost 요청에서 표식이 승인 발췌의 별도 문자열에만 있고 도구 선언이 없는지 대조한다. HTTP 200에 정상 텍스트와 범위 밖 슬롯의 합성 도구 응답을 함께 반환하면 `InvalidResponse`여야 한다. 편집 검토 창·적용 메시지·Undo 항목 없이 문서 리비전과 양쪽 파일이 유지되는지 확인한다. 정상 텍스트의 명시 편집 승인과 기존 원본 교체 거절은 대조군이다. 제품 수정은 없다.

```powershell
& $testExe --exact window::window_model_agent_test::window_citation_rewrite_test::native_openai_citation_rewrite_menu --include-ignored --test-threads=1 --nocapture
```

기능은 `native-isolated-desktop-tests,model-loopback-tests`다. `git diff --check`를 통과했다. Cargo·링크·HWND와 실제 공급자는 실행하지 않았다.
