# NR-11 N012 본문 글자 스타일 범위

기준 `7f39da54cd6d837d7ea7c786a421ba7a8aa0bf0a`, 고정 엔진 `51a97fdb577378f1`. 앱 포트는 같은 본문 문단의 두 UTF-8 경계와 저장된 글자 스타일 ID를 받는다. 비어 있는 본문 범위를 거절하도록 보완했다. 기존 엔진 검사가 문단 스타일 ID, 없는 ID, 잘못된 글자 모양 및 글꼴 참조를 거절한다. 명시 ID가 선택한 글자 정의를 식별하며 이름으로 대체하지 않는다.

기존 역선택 검사에 별도 원형 문단 스타일, 다음 스타일 연결과 그 스타일을 사용하는 이웃 문단을 추가했다. HWP/HWPX 각각에서 범위 밖 밑줄, 이웃 문단 모양 및 원형·다음 스타일 연결, 빈 범위·잘못된 ID·UTF-8 중간·여러 문단 거절, 원본 파일 보존과 한 단계 Undo/Redo를 대조한다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --test native_character_format declared_character_style -- --nocapture
```

Windows GNU 환경과 격리 임시 폴더 `build/rhwp-wrap/n012-temp`를 사용한다. 로그는 `build/rhwp-wrap/n012-character-style.log`다. Win32 메뉴와 한컴 한글 직접 비교는 이번 범위에 포함하지 않았다.

**2건 통과.** 일반 본문 역선택과 기존 동일 중첩 셀 회귀가 통과했다. 본문 검사에서 적용·Undo·Redo 결과를 각각 저장 후 재열었다.
