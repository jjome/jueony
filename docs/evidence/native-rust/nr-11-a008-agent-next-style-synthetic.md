# R12 / NR-11 A008 합성 승인

기준은 `03e358da`다. Native의 `Jueony::next_paragraph_style`과 `set_next_paragraph_style`은 Host와 Editing을 거쳐 `rhwp-wrap`의 기존 스타일 정의를 읽고 한 개의 연결 변경을 편집 이력에 기록한다. 엔진은 유효한 문단 모양 참조를 요구하며 보호된 원본 ID 0, 잠긴 정의와 비정규 HWP 스타일 레코드를 거절한다.

Windows 테스트에서만 합성 승인 포트를 사용한다. 앱이 현재 일반 본문의 위치, 편집기 식별자, 문서 리비전과 본문을 캡처한다. 요청의 원본 ID는 해당 문단이 사용하는 명시 저장 스타일과 일치해야 하고 목적지 ID는 문단 스타일 목록에 있어야 한다. 승인 뒤 동일 형식 사본에 기존 편집 포트를 실행하고 전체 페이지 레이아웃과 모든 문단 스타일의 ID·이름·다음 연결을 대조한다. 결과 사본을 별도 파일에 저장해 다시 열고 같은 비교를 수행한 뒤, 실제 앱 이력에 변경을 반영한다.

기존 웹 계약의 `set_next_paragraph_style`은 공유 스타일 정의의 편집을 승인한다. Native의 본문 교체와 책갈피 승인 경로는 선택이나 위치에 결부된다. 스타일 연결은 같은 원본 정의를 쓰는 다른 문단의 다음 Enter에도 영향을 주므로, 생산 연결에는 공유 정의의 적용 범위를 표시하는 별도 승인과 문서 전체 필드·리소스 보존 검증이 필요하다. 합성 검사는 일반 본문 한 문단의 고정 문서와 페이지 레이아웃·문단 스타일 목록을 사용한다. 잠재적 참조의 전체 열거, 실제 승인 화면, 외부 모델 호출은 검증 범위 밖이다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native synthetic_next_style_review -- --nocapture
```

Windows GNU 도구 환경은 `scripts/test-native-reference.ps1`의 설정을 따른다. 기존 고정 엔진을 사용하고 `TEMP`와 `TMP`는 작업 트리의 `build/rhwp-wrap/a008-agent-temp`를 가리킨다. 로그는 `build/rhwp-wrap/a008-agent-synthetic.log`에 기록한다.

**1건 통과.** HWP와 HWPX 각각에서 잘못되거나 보호된 ID, 현재 문단과 다른 원본 ID, 동일 값, 다른 편집기, 이동한 위치, 오래된 리비전을 거절했다. 승인 없이 제안을 폐기한 뒤 승인한 변경 한 건만 이력에 기록됐다. 사본 재열기 비교, 본문과 문단 스타일 ID 유지, Undo/Redo, 디스크 원본 바이트 보존을 확인했다.
