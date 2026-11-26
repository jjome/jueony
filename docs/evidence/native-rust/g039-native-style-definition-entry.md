# G039 네이티브 스타일 정의 편집 진입점

기준은 `485eda143e939eff84d1bfa775a07bc8d8e6a8e0`이다. 정규 Win32의 기존 공유 문단 스타일 정의에서 글자·문단 모양을 갱신하는 진입점은 확인되지 않았다.

- `window.rs`와 `window_body_style.rs`의 스타일 메뉴는 기존 스타일 적용, 이름 변경, 새 정의 생성과 가져오기·내보내기를 연결한다. 이름 변경은 `confirm_current_style_rename`에서 대상을 확인한 뒤 `run_formatting_edit`로 넘긴다. `rhwp/paragraph_alignment.rs`의 `rename_paragraph_style`은 `local_name`을 갱신하고 `replace_paragraph_style_definition`은 모든 구역이 그대로 유지된다는 조건을 검사한다. 이 경계로 상속 모양의 전파를 수행할 수 없다.
- 준비 엔진의 `wasm_api.rs`에 `HwpDocument::update_style_shapes`가 있다. 새 모양 레코드를 만들고 스타일 정의를 갱신한 뒤, 코어 내부의 `propagate_style_shape_references`를 호출한다. 네이티브 래퍼에서 해당 갱신을 호출하는 곳은 각주·머리말·중첩 셀 검수다. 웹의 `style-package-native.ts`에도 호출이 있지만, `createStyle`로 먼저 만든 가져오기 전용 ID를 초기화하고 기존 정의가 그대로인지 검사한다.
- 기존 `paragraph_style_owners`는 `check_plain_style_references`를 거쳐 본문 문단과 다음 스타일 링크를 반환한다. 특수 영역의 완전한 소유자·보호 검사를 이 API의 성공 결과로 대체할 수 없다.

## 최소 후속 경계

1. 엔진이 기존 전파 및 재조판을 재사용하는 인메모리 호출을 제공하면, `rhwp-wrap`에서 기존 문단 스타일 하나의 정렬 변경만 받는 타입화된 포트를 먼저 검증한다. 명시적 스타일 ID와 검토 시점의 모양 참조, 대상의 잠금과 보존 가능성, 모양 리소스 ID 한도를 변경 전에 검사한다. 첫 사례는 기존 소유자 검사가 지원하는 평면 본문으로 제한한다. 특수 영역이 있는 문서는 그 영역의 소유자와 보호 상태를 검증할 수 있을 때까지 거절한다.
2. 래퍼의 `atomic_edit`과 편집 서비스의 `record_optional_change`를 사용한다. 현재 탭·문서 리비전·검토한 정의를 재확인하고, 실제 변경에만 Undo 한 건을 기록한다. 엔진 전파는 목표 스타일의 상속 모양만 바꾸고 직접 모양과 다른 스타일이 공유하는 기존 리소스는 보존해야 한다. 저장·재파싱으로 활성 문서를 교체하는 경로는 추가하지 않는다.
3. 후속 검증은 양형식에서 상속 문단, 직접 정렬 문단, 같은 모양 리소스를 쓰는 다른 스타일을 한 시료에 놓는다. 현재 조판, Undo/Redo, 동일 형식 사본 재열기를 대조하고 잠금·오래된 승인·미지원 소유자는 문서와 이력이 그대로인지 검사한다. 이 호출과 보존 검사를 통과한 단일 범위에 기존 모달의 대상 재확인을 연결한다.

## 재현과 실행 범위

```powershell
rg -n 'update_style_shapes|updateStyleShapes' apps engine -g '!*.patch'
rg -n 'rename_paragraph_style|replace_paragraph_style_definition|paragraph_style_owners|check_plain_style_references|record_optional_change' apps/editor-native/src engine/rhwp-wrap/src
rg -n 'fn (update_style_shapes|propagate_style_shape_references)' <준비-엔진-src>
```

이번 후보는 소스 호출 경로를 확인한 근거다. 새 Windows 링크·메뉴 실행은 하지 않았다. 기존 양형식 실행 결과는 [머리말](g039-direct-header-style-propagation.md), [각주](g039-direct-footnote-style-propagation.md), [중첩 셀](g039-nested-cell-style-propagation.md)에 있다.
