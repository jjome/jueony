# NR-11 A009 합성 승인과 사본 검증

기준은 `60d80fcdb9aec65e1b85d319c18617d4e5c1bb2e`, 준비 엔진은 `51a97fdb577378f1`이다. 앱 조회는 현재 문서 리비전을 검증한 뒤 래퍼에서 일반 본문 주소와 들어오는 다음 스타일 링크를 읽는다.

테스트 전용 승인 포트는 앱이 지정한 본문 문단의 현재 스타일 ID를 고정하고 기존 Agent 비교 텍스트에 표시 이름 전후와 참조 주소를 넣는다. 승인 후 같은 형식 사본에 기존 이름 변경 포트를 적용하고 저장 후 재열어 정의 목록, 전체 쪽 배치, 참조 소유를 비교한다. 사본 검사가 끝난 뒤 실문서에 한 번 반영한다. 조회가 특수 영역의 참조를 확정할 수 없는 경우 승인 대상을 만들지 않는다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native a009_synthetic_style_rename -- --nocapture
```

Windows GNU 도구와 격리 합성 문서만 사용한다. 로그는 `build/rhwp-wrap/a009-approval.log`다. 비교 텍스트는 실제 Agent 자료형으로 검사하며 승인 창 표시, 실제 탭 전환 전달, 출시 메뉴와 전송은 이번 범위 밖이다.

**1건 통과.** HWP·HWPX에서 승인 폐기 후 지문 보존, ID 0·동일 이름·중복 이름·표가 있는 문서·다른 편집기·오래된 리비전 거절, 사본 저장 및 재열기, 본문·정의 ID·다음 링크 보존을 확인했다. 한 단계 Undo 후 최초 인코딩의 SHA-256과 일치했고 디스크 원본은 그대로였다.
