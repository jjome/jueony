# G021 인접 두 문단의 개별 여백 빠른키

기준 `9e7290078bb6f30c9887d4158d1b2f4e2ee4e5e1`. 단일 본문의 왼쪽·오른쪽·첫 줄·양쪽 증감, Undo/Redo, 동형식 재열기, 조합 중 및 조합 직후 입력 보호는 기존 [G021 Win32 근거](nr-11-g021-paragraph-measure-shortcuts.md)와 257패치 통합 표적에서 확인했다. Ctrl+Shift+E/O는 Windows 제품의 PDF 내보내기·열기이며 해당 여백 조작은 기존 Ctrl+Alt+F5 및 Ctrl+F5로 수행한다.

현재 네이티브는 두 인접 일반 본문 역선택에서 양쪽 여백만 한 번에 변경했다. 왼쪽만 또는 오른쪽만 증감할 때도 기존 두 문단 원자 편집과 선택 복원을 사용한다. 새 단축키나 범위 규칙을 추가하지 않았다. 첫 줄 빠른키의 여러 문단 거절과 기존 조합 가드는 유지한다.

기존 정확 HWND 표적 `window::window_paragraph_measure::tests::g021_paragraph_measure_keys_roundtrip_and_preserve_input_target`에 HWP/HWPX의 왼쪽 증가·오른쪽 감소, 반대쪽과 원문 유지, 작업별 한 번 Undo와 동형식 재열기 단언을 추가했다. 두 변경 파일의 Rust 2024 구문 검사와 `git diff --check` 통과. 새 타입 검사·링크·실제 HWND는 미실행이다. 특정 한글 2024 버전에서의 물리 키 전달, 첫 줄 증감량, 복합키 동등성은 별도 검증 범위다.
