# NR-11 G036 글자 스타일 선택 범위 적용

기준은 `1b357d40f6641f724086f05b46c5e9993eddb055`다. `Jueony::character_style_declarations(version)`는 현재 문서의 유효한 글자 스타일 ID와 이름을 읽는다. `Jueony::apply_character_style(version, selection, style_id)`는 선언이 참조하는 글자 모양을 선택 범위에 적용한다. 편집 결과는 기존 Undo/Redo의 한 항목이 된다. 이미 동일한 모양인 범위에 다시 적용하면 버전을 유지한다.

`CharacterStyleSelection::Body`는 같은 일반 본문 문단의 UTF-8 앵커와 캐럿을 받는다. `CharacterStyleSelection::NestedCell`은 검증된 중첩 셀의 단일 말단 문단 주소와 그 문단 안의 UTF-8 앵커·캐럿을 받는다. 두 경우 모두 역선택을 정규화한다. 잘못된 글자 경계, 문단을 가로지르는 본문 선택, 잘못된 셀 경로, 보호 또는 병합 셀, 오래된 버전과 부적합한 선언은 적용을 거절한다. 스타일 정의나 문단의 스타일 연결을 바꾸지 않는다.

고정 엔진의 기존 글자 모양 ID 편집 포트를 사용한다. 편집 전 HWP 원본 구역 스트림을 보존할 수 있는지 검사한다. 적용 직후 대상 범위 및 주변 글자 모양, 열린 문서의 스타일·리소스, 다른 구역과 원시 리소스의 일치 여부를 확인한다. 비교에 실패하면 엔진 체크포인트로 복원한다. 검증된 rhwp 소스 ID는 `51a97fdb577378f1`이며 패치 254개 해시가 매니페스트와 일치했다.

## Windows GNU 표적 검사

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib nested_cell -- --nocapture
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --test native_character_format -- --nocapture
```

래퍼 2건과 편집기 통합 5건이 통과했다. HWP와 HWPX 각각에서 본문과 중첩 셀 역선택, 한글과 보조 평면 문자 경계, 잘못된 대상 거절, 적용·Undo·Redo 후 별도 파일 저장과 재열기, 원본 파일과 인접 서식을 확인했다. 로그는 각각 `build/rhwp-wrap/character-style-wrapper.log`와 `build/rhwp-wrap/character-style-host.log`에 있다. 편집기 API까지 연결했다. Win32 메뉴와 외부 한컴 앱 비교는 이번 검증 범위에 포함하지 않았다.
