# NR-17 R05 · 이미 보호된 원본 저장의 Windows 승인

기준 `df6cc85a0`. 보호 사본 편집에서 새 암호 사본이 기본이다. 사용자가 원본 저장을 선택한 경우에만 편집한 개정을 보유한 세션의 정확한 경로를 표시한다. 확인 기본 버튼은 아니요다. 승인 뒤에는 비어 있는 마스킹 창에서 기존 암호를 다시 입력하고, 해당 업무 원본의 변경 권한과 파일 바인딩을 검증한 뒤 저장한다. 처음 입력한 암호는 원본 승인 전에 폐기한다. 일반 편집 탭·자동 복구의 생성 및 삭제는 이 경로에서 호출하지 않는다.

격리 HWND 표적은 경로 표시, 취소, 틀린 재입력, 공유 잠금으로 인한 저장 실패, 재입력 직전의 동일 바이트 파일 교체, 성공 후 기존 암호로 재열기를 양형식에서 검사한다. 저장 결과 재열기 안내는 GUI의 테스트 전용 결과 주입으로 판별한다. 실제 공유 잠금에 의한 게시 후 읽기 확인 실패는 [파일 포트 시험](nr-17-r05-protected-original-save-7ac68c54.md)에서 검증했다.

기존 Windows 저장소와 같이 원본 최종 파일 ID 확인과 교체 호출 사이에 경합 구간이 있다. Windows 파일 ID 조건부 교체를 제공하지 않으며, HWND의 교체 주입은 최종 확인 전이다. 이 변경은 평문 원본을 암호화하거나 기존 복구본을 삭제하지 않는다.

실행 표적

- `window::window_tabs_test::window_protected_open_test::native_protected_save_original_hwp`
- `window::window_tabs_test::window_protected_open_test::native_protected_save_original_hwpx`
