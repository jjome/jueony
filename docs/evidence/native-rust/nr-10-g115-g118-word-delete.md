# NR-10/G115·G118 Windows 단어 삭제

기준은 `86798a66`이다. 레거시 분류는 `2c751866`의 `apps/editor/src/shortcuts/word-boundaries.ts`, 셀 보호는 `2a0a60fe`의 `apps/editor/src/shortcuts/cell-word-deletion.ts` 및 해당 통합 패치를 대조했다.

- Ctrl+Backspace는 바로 앞 공백과 인접 문자 분류의 연속 구간을 삭제한다. Ctrl+Delete는 현재 분류와 바로 뒤 공백을 삭제한다. 한글, 라틴 문자, 숫자, 공백, 나머지 문자의 레거시 분류를 유지한다. UTF-8 바이트 경계는 Unicode scalar 단위로 계산하며 길이 제한이 없다.
- 기존 명시적 텍스트 선택은 일반 삭제 보호 경로를 사용한다. Ctrl+Delete의 자동 범위는 일반·중첩 셀 끝에서 같은 셀의 바로 다음 문단과만 병합한다. 중첩 주소에는 상위 셀의 문단 및 각 제어 위치가 포함된다. 셀 블록에서는 문자를 삭제하지 않는다. 본문 문단 경계에서는 기존 같은 구역 문단 병합 계약을 사용한다.
- 버전 및 범위 확인과 원자적 엔진 편집을 거쳐 성공 시 Undo 한 항목을 기록한다. 잘못된 UTF-8 경계, 보호 영역, 다음 문단이 없는 셀 끝은 변경과 이력을 만들지 않는다.

## Win32 재현

준비 엔진의 `native-preview-cached-page-tree.patch` 해시를 대조해 동일한 캐시를 사용했다. `native-isolated-desktop-tests`를 활성화한 Windows 테스트 실행 파일에 아래 필터를 전달한다.

```powershell
& 'build/rhwp-wrap/parallel-02/word_win32.exe' native_word_delete_preserves_exact_body_and_cell_boundaries legacy_word_classes g019_ --nocapture --test-threads=1
```

비활성 데스크톱에서 실제 HWND의 키 메시지 경로와 한글·이모지 및 80자 단어가 든 HWP/HWPX 문서로 검사한다. 일반·중첩 셀의 다음 문단 병합, 마지막 문단에서 no-op, 저장·재열기 및 Undo를 검사한다. 로그 경로는 `build/rhwp-wrap/parallel-02/86798a66-word.log`이다.

F3 선택 확장, 본문의 구역 간 병합, 레거시 전용 표 행 삭제 매핑은 이관 범위에 포함되지 않는다. Microsoft 두벌식 물리 입력 및 한컴 한글 직접 비교는 `NOT_RUN`이다. 한글 문자열은 테스트 문서에 포함했고 G019는 비활성 창의 합성 TSF 콜백을 사용했다.
