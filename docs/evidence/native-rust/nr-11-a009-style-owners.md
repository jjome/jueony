# NR-11 A009 문단 스타일 참조 조회

기준은 `ed408191e9856f8cebb44af3d5c635f0199f882c`, 고정 엔진은 `51a97fdb577378f1`이다. `rhwp_wrap::Document::paragraph_style_owners(id)`는 저장된 문단 스타일에 대한 명시 참조를 조회한다. 결과는 섹션과 문단 순서의 본문 주소 및 정의 ID 순서의 들어오는 다음 스타일 링크다. 자기 링크도 포함한다. 결과를 승인에 사용하는 호출자는 같은 문서 리비전에 묶어야 한다.

순서 변경 경로가 쓰던 참조 검사를 공통화했다. 표를 포함한 별도 스토리, 해석할 수 없는 레코드, 유실된 스타일 ID 및 모양 참조가 있는 파일은 `UnsupportedContent`로 거절한다. 조회는 이름이나 이력을 수정하지 않는다.

```powershell
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib g038_ -- --nocapture
```

Windows GNU 로컬 도구와 합성 문서를 사용한다. 로그는 `build/rhwp-wrap/a009-style-owners.log`다. 앱 Agent 승인 화면, 적용과 Undo, 운용 메뉴·전송 연결은 후속 범위다.

**2건 통과.** HWP·HWPX에서 서로 다른 섹션의 명시 참조와 서로 다른 정의의 다음 스타일 링크를 조회했다. 조회 전후 같은 형식의 인코딩 바이트가 같았다. 표가 있는 문서의 조회를 거절했고 스타일 순서 변경의 기존 검증도 통과했다.
