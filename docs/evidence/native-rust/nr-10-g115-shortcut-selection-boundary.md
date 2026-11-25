# NR-10 G115 Unicode 단어 삭제와 F3 회귀

기준은 `f794d811d4eb3d6a5773fb843cbc80e689034338`이다. 본문 80자 단어의 양방향 삭제와 한글·보조 평면 혼합 문자 경계에 기존 50자 상한이 없음을 확인한다. 직접 셀과 중첩 셀은 해당 셀 문단 주소로 처리한다. 선택된 중첩 셀 문단에서는 UTF-8 양 끝을 확인하고 방향과 관계없이 선택 범위만 제거한다. 빈 F3 블록, 본문의 복합 구역 및 셀 끝 거절은 기존 방식대로 확인한다.

A026에서 허용한 뒤 구역의 독립 표 하나는 Ctrl+Delete가 호출하는 공용 구역 병합의 범위를 넓혔다. 단축키 진입점에서만 해당 독립 표를 차단한다. 테스트는 같은 문서를 별도로 열어 공용 병합이 실제 가능한 시료임을 먼저 확인하고, HWND 단축키에서는 편집과 Undo가 모두 no-op이며 새 사본에 원래 표 주소와 바이트가 남는지 비교한다.

준비 엔진 `2d33cc40da36477e`의 256패치 매니페스트와 기존 Windows GNU Rust 1.93.1 오프라인 의존 캐시를 재사용했다. 격리 HWND에만 합성 키 입력을 전달한다. 외부 한컴 한글, 물리 두벌식과 사용자 입력 환경은 사용하지 않았다.

```powershell
& ./build/g115-final/build.ps1
& ./build/g115-final/editor.exe native_word_delete native_f3_up_down native_f3_and_ctrl_delete native_ctrl_delete_does_not_inherit legacy_word_classes --test-threads=1 --nocapture
git diff --check
```

작업트리의 빌드와 시험 로그는 `build/g115-final/build.log`와 `build/g115-final/win32.log`에 둔다.

최종 실행에서 순수 문자 경계 표적 1건과 양형식 격리 HWND 표적 4건이 통과했다. HWP/HWPX에서 역선택한 보조 평면 문자만 삭제되고 인접 셀 문단과 원본 파일은 그대로였다. 단일 Undo 사본을 기준 바이트와 비교했다. A026 시료는 공용 병합에서 허용됐으며, 실제 Ctrl+Delete에서는 구역·표 주소·원본 바이트가 유지됐다.
