# 60차 독립 정적 준비

승인 기준 a6cdddabc. N015 03142fae → 409509855, N032 c5b23a80 → a866553b 순으로 적용했다. stable patch ID는 각각 a65df911913ceab8c458acc524786ba92fdd3fb6과 5e412c64b79cfacc3cf93f0b6ed854aff41e062d로 원본과 일치한다. 59차 b5cd2613을 보존했다.

앱 bin jueony-editor-native에서 각각 --exact --nocapture --test-threads=1로 실행한다.

- window::window_tabs_test::window_table_caption_test::n015_equation_and_inline_picture_independent_owner_proofs_in_both_formats. native-isolated-desktop-tests. 내장 equation-inspector.hwpx의 빈 문단에 PNG를 삽입해 HWP/HWPX를 만들고 소유자를 각각 클릭한다. 수식 paint 증표와 PNG 픽셀, 재열기·원본 지문 거절을 검사한다. 제품 혼합 선택이나 공용 보기 스키마는 변경하지 않는다.
- window::window_model_agent_test::window_a001_model_test::a001_openai_menu_sends_only_approved_prompt_and_opens_an_approved_new_tab. native-isolated-desktop-tests,model-loopback-tests 및 --include-ignored. 기존 합성 localhost와 폐기 경로의 동명·동본문 충돌 뒤 새 경로로 Save As하고 재열기한다. 반복 완료에서 탭·리비전·파일·검토 1회, 추가 연결 0건과 단일 Undo를 대조한다. 제품 워커는 변경하지 않는다.

임시 기준 대비 59차와 직접 겹치는 변경 파일은 없다. 59차 결과 뒤 N015 v9/v10과 N016 세대 기반 별도 복원, N021 입력 라우팅이 두 독립 클릭과 기존 보기 검증에 유지되는지 다시 대조한다. N032는 공용 R10 동의·응답 및 기존 완료 슬롯 등록과 재확인한다. Git diff --check, 패치 지문과 등록을 확인했다. Cargo·링크·실행은 하지 않았다.
