# NR-11 G020 기본 스타일 번호키

기준은 `a9741abaf109d03f29804e6949d8295a74478a87`, 준비 엔진은 `51a97fdb577378f1`이다. 37번 구현 결과에 기록된 매핑대로 윗줄 Ctrl+1은 바탕글, Ctrl+2는 본문, Ctrl+3~0은 개요 1~8이다. 문서 안에서 이름이 정확히 일치하는 유일한 유효 문단 스타일을 찾는다. 이름이 없거나 중복이면 적용하지 않는다. 숫자패드와 Alt/Shift 조합에는 등록하지 않았다. G021 조합과 기존 서식 메뉴는 유지한다.

주 편집 창에 포커스가 있고 일반 본문 한 문단에서만 실행한다. 셀, 개체, 여러 문단 범위, 모달, TSF 조합과 오래된 대상은 거절한다. 기존 스타일 포트가 직접 문단·글자 모양과 본문을 보존하면서 스타일을 변경한다. 반복 키와 같은 스타일 재적용은 이력을 만들지 않는다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- g020_default g021_paragraph_measure body_style_selection_preserves --nocapture --test-threads=1
```

기존 Windows GNU 도구를 사용한다. 작업 트리의 `build/rhwp-wrap/g020-temp`에 임시 파일을 격리하고 `build/rhwp-wrap/g020-win32.log`에 결과를 기록한다. 한컴 한글 키 표시는 37번 근거를 따랐으며 이번 작업에서 한컴 한글 직접 비교는 실행하지 않았다.

**3건 통과.** G020은 Ctrl+2 한 키의 HWP·HWPX 적용, 모달 플래그와 실제 TSF 조합 상태 차단, 같은 스타일 재적용, Undo/Redo 재열기, 밑줄·원문 보존을 확인했다. G021 여러 문단 범위 차단과 기존 스타일 선택 직접 서식 보존 검사도 통과했다. G020의 셀·여러 문단에서의 직접 키 입력과 나머지 아홉 키의 문서별 재열기는 미실행이다.
