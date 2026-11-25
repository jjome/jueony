# NR-11 N012 가져온 글자 스타일의 일반 저장

기준 `bce64234814c2c6d2bb094d7b1fc86dfa8feaa89`. N011을 통해 단일 글자 스타일 선언을 가져오고 기존 `CharacterStyle` 메뉴에서 역선택한 일반 본문 `한🙂`에 적용한다. 사본 내보내기 대신 원래 열린 합성 파일에 정규 `Save` 명령을 실행하고 별개 편집기로 재열어 대조한다.

고정 엔진의 `model/paragraph.rs`의 `CharShapeRef`는 시작 위치와 글자 모양 ID를 갖는다. HWP `serializer/body_text.rs`의 `PARA_CHAR_SHAPE`는 두 필드를 쓴다. HWPX `serializer/hwpx/section.rs`는 본문의 `hp:run`에 `charPrIDRef`를, `serializer/hwpx/header.rs`는 이름을 가진 `hh:style` 선언에 `charPrIDRef`를 쓴다. 문단의 `styleIDRef`는 문단에 속한다. 따라서 가져온 이름과 선언의 모양, 본문 범위의 모양 참조는 저장으로 남는다. 같은 모양을 공유하는 두 이름의 선택 이력은 본문 런에서 구별할 수 없다. 기존 저장 표현과 메뉴를 재사용한다.

복합 서식, 특수 영역 및 혼합 N011 패키지는 범위 밖이다. 실제 사용자 파일, 실제 모델 및 별도 한컴 앱은 사용하지 않는다.

## 실행 근거

- 지정 `release-3316c2aa/receipt.json`이 생성된 뒤 `pwsh -NoProfile -File build/n012-durable-style-bce64234/build.ps1`을 실행했다. 정리된 이전 이력 캐시 대신 릴리스가 사용한 동일 이력 소스의 오프라인 캐시를 읽었다. 종료 0. `build.log` SHA-256 `1490686affe80fda45bbae8ee0251ddf2c5fac0a46b3ddb0e99784ba5c78997c`.
- `pwsh -NoProfile -File build/n012-durable-style-bce64234/test.ps1`은 별도 데스크톱·폐기 프로필로 `harness.exe --exact window::window_body_style::tests::n012_imported_character_style_ordinary_save_preserves_definition_and_range --nocapture --test-threads=1`을 실행했다. 종료 0, 표적 1개 통과. `test.log` SHA-256 `24beec0aa9fbf3824aaeea325144500f7ad0804074cbde1458b0f2532681f982`.
- HWP와 HWPX 각각에서 적용·한 번 Undo·한 번 Redo 후 일반 저장하고 새 편집기로 재열었다. 가져온 이름과 스타일 선언 및 글자 모양 ID, 대상 범위 밖의 글자, 이웃 문단과 문단 스타일은 유지됐다. 기존 굵기·기울임을 같은 값으로 지정하는 직접 서식은 무변경으로 끝났지만 스타일 메뉴는 선택 범위에 저장된 전체 글자 모양을 적용했다. 스타일 이름 충돌, 낡은 역선택 및 같은 바이트의 파일 교체를 거절했다. 같은 스타일을 다시 적용해도 이력을 추가하지 않았다. 가져오기 원본 파일의 바이트는 유지됐다.

검증 범위에서 저장 경로 결함을 찾지 않아 후보는 회귀와 근거만 추가한다.
