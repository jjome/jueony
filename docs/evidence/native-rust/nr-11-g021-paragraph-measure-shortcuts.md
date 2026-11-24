# NR-11 G021 문단 여백·첫 줄 빠른키

기준은 `5cf1225d`다. 기존 `Jueony::set_paragraph_geometry`에서 일반 본문 한 문단의 왼쪽·오른쪽 여백과 첫 줄 위치를 1pt씩 증감한다. 같은 문단의 선택과 캐럿을 유지한다. 양쪽 여백은 함께 변경해 키 한 번당 이력 한 건을 만든다. 키 반복은 같은 1pt 동작을 재실행한다. 좌우 0~999pt 및 첫 줄 -999~999pt에서는 한계에서 멈춘다. 기존 값이 범위 밖인 조절 대상은 작업 전체를 거절한다.

| 대상 | 감소 | 증가 |
| --- | --- | --- |
| 왼쪽 | Ctrl+Alt+F5 | Ctrl+Alt+F6 / Ctrl+Shift+G |
| 오른쪽 | Ctrl+Alt+F8 / Ctrl+Shift+F | Ctrl+Alt+F7 / Ctrl+Shift+D |
| 첫 줄 | Ctrl+F5 | Ctrl+F6 / Ctrl+Shift+I |
| 양쪽 | Ctrl+F7 | Ctrl+F8 |

Ctrl+Shift+E는 PDF 내보내기, Ctrl+Shift+O는 열기, Ctrl+Shift+F6은 문서 포커스 전환에 남겨 뒀다. 지정된 조합은 주 편집 창의 문자 변환 전에 소비된다. TSF 조합 중, 잠금이나 미완료 입력, 입력 처리 중 탭·리비전·캐럿·선택의 변경, 모달, 드래그, 여러 문단 범위나 셀과 개체 선택에는 조절을 실행하지 않는다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- g021_paragraph_measure first_line_indent_moves body_spacing_moves_next native_special_spaces g019_cancellation --nocapture --test-threads=1
```

Windows GNU 도구 설정은 `scripts/test-native-reference.ps1`을 참고한다. 임시 파일과 로그는 작업 트리의 `build/rhwp-wrap/g021-temp`와 `build/rhwp-wrap/g021-paragraph-measure-win32.log`에 둔다. 합성 키 메시지와 TSF 서비스를 사용한다. 한컴 한글 2024의 물리 키 전달, 첫 줄 조절량과 양쪽 여백 실측은 미실행이다.

**5건 통과.** G021은 HWP·HWPX 각각에서 좌우·첫 줄·양쪽 조절, 반복, 0에서 무변경, 보조 평면 문자를 포함한 역선택 유지, 모달 상태 차단, 여러 문단 선택 차단과 Undo/Redo 후 재열기를 대조했다. 이웃 문단·밑줄·문단 간격·원본 바이트를 보존했다. 모달은 편집 창의 모달 플래그를 설정해 키를 보내는 방법으로 검사했다. TSF 조합 중에는 서식과 원문을 유지했다. 조합 종료 직후 대기 입력을 처리해 리비전이 바뀌면 본문 입력만 한 건 반영되고 여백은 그대로였다. 기존 들여쓰기·문단 간격·특수문자·G019 포커스 손실/조합 취소 검사도 통과했다.
