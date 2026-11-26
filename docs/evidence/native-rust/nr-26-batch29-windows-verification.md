# NR-26 29차 Windows 통합 검수

로컬 main e87bc9c7344cf212c70d679b03be7c6d3210f118에 bc1cafa0e9484e19bfdf5b941fc49b739026f4d1, aa949a8e6f1d2e96e7511259a4f6cf093291153b를 적용한 준비 후보 81e7617c833cd66bcd14d0146a39c5c8935fdecd. 별도 최종 ref에 763cfd6a81283c004436278a3caece90697b1a8b를 적용했다. 실제 실행 6701e506843ec204cb95d504004ab3754c472dab, 트리 131fe0c8506332d1befc1432e52b22d0fb504504. git diff --check 통과. 공식 257 ccf528d99a449241과 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390, 메뉴 ID 294개 중복 0을 확인했다.

잠긴 오프라인 Windows GNU 일반·격리 타입, 격리 앱 단일 저메모리 링크, --list 모두 종료 0. 링크 직전 가용 물리 4,292,452,352바이트, 커밋 여유 32,638,803,968바이트, 경합 컴파일러 0개. 목록 851개에서 새 폐기 프로세스로 각 정확 표적 1개씩 6/6 통과했다. 실패·미등록·시간 초과 0이다.

| 정확 HWND | 결과 |
| --- | --- |
| native_protected_selected_page_hwp | 통과 |
| native_protected_selected_page_hwpx | 통과 |
| native_protected_first_page_hwp | 통과 |
| native_protected_first_page_hwpx | 통과 |
| s014_s015_native_zoom_limits_and_corrupt_document_view | 통과 |
| g025_native_zoom_modes_round_trip | 통과 |

보호 선택 쪽 양형식은 선택된 실제 GDI 논리 글꼴의 굵기·기울임과 변경 파일의 그리기 거절을 확인했다. 실제 픽셀 두께는 계측하지 않았다. 배율은 초기 ActualSize 메뉴부터 Ctrl+휠·숫자패드 15–300% 한계, 300% 저장, 손상 시 쪽 맞춤 및 파일 보존까지 양형식에서 통과했다. 28차 Ctrl+1 초기 실패는 별도 근거로 보존했다. 793개와 28차의 중단/타입/실행 출력 등을 포함한 최종 852개, 합성 시료 네 파일의 실행 전후 SHA-256이 모두 일치했다.

| build/nr26/batch29-final 산출물 | SHA-256 |
| --- | --- |
| product.tar | 6cc3125e0c368a3cea446dd26b60d8a8c9ae2e424770dd04648b17c02b9bfa7c |
| isolated-app-tests.exe | e5a580211e5d127d1ee8084552233bf5203fb897f3ce7c0457a72e8658ccc341 |
| type-regular.log | c6704419e45a4935587bc83e32d3e603de04cd47e6e29a7d1deb73834fcf3ce1 |
| type-isolated.log | 0d004c26a536385ae0afe27c777185f11ee8462b6610b9dcf087e03dfb8007d1 |
| cargo-test.jsonl | 468979dac35e6dbefca0476ad40e0329861f9fb2ff4cca7b98ca38a0f57d89fd |
| hwnd-driver.log | a86648e80ac455035b48119057d047888b7e72976f487f251f841a6767016637 |
| preserved-before / after.json | a69ca80b492aeea46e091d7a7c6dcca5770e63008b6dc8b1f862dfe741523698 |
| fixture-before / after.json | edfa67b062a714c722cefade19128976410013edbfc25abd075380c7d970a380 |

각주·AI 이력 신규 후보, 정규 설치, 한글 2024, 외부 모델·실계정 및 물리 장치는 미실행이다.
