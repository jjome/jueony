# G110 네이티브 범위와 검증 경계

검토 기준은 로컬 main `86d532ed8`이다. 체크리스트는 본문 문서·문단·화면 경계 선택, Ctrl+T 선택 삭제, 붙여넣기 대화상자, 글자 크기 반복, 첨자 순환과 글꼴 이동을 명시한다. 현재 제품 경로와 격리 실행 근거를 대조했다.

- 경계 선택은 Shift+Home/End와 Ctrl+Shift+Home/End의 본문 경로, 시각 줄과 Unicode 범위, 순·역방향, 비대상 셀·TSF·모달 거절을 양형식에서 확인했다. [문서 경계](nr-04-g110-document-edges-4a9c0fdb.md) · [시각 줄 범위](nr-04-g110-render-tree-line-range.md)
- 선택 삭제는 제품의 일반 Delete로 양형식 역방향 혼합 Unicode, 단일 Undo/Redo, 동형식 재열기와 원본을 확인했다. 체크리스트에 적힌 Ctrl+T는 정규 Windows 창에서 **새 문서 탭**이다. 선택 삭제는 제공되며, 이 키 배정을 유지하는 한 체크리스트의 레거시 키 자체는 예외로 기록해야 한다. [선택 삭제](g110-delete-reverse-unicode-selection.md) · [257패치 실제 통합 PASS](nr-26-24c6db642-batch3-integration.md)
- 붙여넣기 선택, 글자 크기 반복, 첨자 순환·직접 적용, 지원 글꼴 슬롯 이동은 양형식 Win32의 편집, 단일 Undo, 저장·재열기, 원본 및 모달·합성 TSF 보호 근거가 있다. [붙여넣기 선택](nr-04-g110-paste-choice-733cc726.md) · [글자 크기](nr-04-g110-body-size-56bea0ae.md) · [첨자와 글꼴](nr-04-g110-direct-script-font-d3f010bb.md)

**현재 네이티브 조작 범위는 구현 종료를 권고한다.** Ctrl+T의 레거시 배정 동등성은 별도 제품 결정이다. 정규 설치본의 이전 Shift+방향키/Ctrl+B 시도는 범위·서식 단언에 실패했고, 포인터 범위와 굵게 메뉴로 변경한 대조에서만 양형식 저장·Undo가 확인됐다. 정규 설치 키 전달, 물리 키보드/IME, 특정 한글 2024 동등성은 검증 대기다. 이번 검토는 읽기 전용 근거 대조이며 새 Cargo, rustc 또는 HWND 실행은 하지 않았다. [설치본 결과](nr-04-g110-installed-body-keys-35d8c0c0.md)
