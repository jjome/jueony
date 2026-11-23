# NR-11 A017 본문 사용자·자동 탭

## 소비자 계약

- `Jueony::paragraph_tabs(version, paragraph)`는 일반 본문 문단의 사용자 탭과 양쪽 자동 탭 설정을 읽는다.
- `Jueony::set_paragraph_tabs(version, paragraph, tabs)`는 전체 탭 설정을 한 번의 편집으로 교체한다. `ParagraphTabs::default()`는 사용자 탭을 비우고 양쪽 자동 탭을 해제한다.
- 탭 위치는 1~283465 HWPUNIT(1/7200인치)이며, 최대 32개를 중복 없이 오름차순으로 전달한다. 정렬은 0 왼쪽, 1 오른쪽, 2 가운데, 3 소수점이다. 채움은 고정 엔진의 0~3 코드다.
- 호출자는 적용 시점에 캡처한 문서 버전과 대상 문단을 전달한다. 지원 대상에 같은 설정을 적용하면 버전과 이력이 유지된다. 실제 변경 뒤에는 반환 버전을 사용한다.
- 잘못된 탭 값은 `InvalidRange`, 오래된 문서 버전은 `StaleVersion`으로 처리한다. 혼합 글자 서식이나 고급 탭 원본 등 엔진에서 편집을 거절하는 경우 `Unsupported`를 처리한다.

래퍼는 기존 탭 정의를 재사용하거나 새 정의를 추가해 해당 문단에만 연결한다. 엔진 적용 뒤 문단, 공유 리소스, 보존 데이터의 예상 밖 변경을 발견하면 편집을 되돌린다.

## 재현 명령

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/tabs-target --lib paragraph_alignment
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/tabs-target --test native_paragraph_tabs
```

실행은 준비된 Windows GNU 도구와 고정 엔진 캐시를 사용한 표적 빌드로 진행했다. `build/rhwp-wrap/tabs-wrapper-tests.exe paragraph_alignment --nocapture`는 6건, `build/rhwp-wrap/tabs-editor-tests.exe --nocapture`는 1건 통과했다. 편집기 검사는 HWP와 HWPX 각각에서 적용·해제 후 재열기, 기존 정렬·문단 간격 보존, 같은 값과 오래된 버전, 순서가 잘못된 값의 거절, Undo/Redo를 확인한다. 실패 및 Undo 후의 바이트는 재열기 직후의 저장 결과와 비교했다.
