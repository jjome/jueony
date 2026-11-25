# NR-13 A026 · 인접 일반 본문 구역 합치기 재검수

기준 `38f70dea`. 래퍼는 두 구역의 모델과 물리적 쪽 경계를 확인한다. Jueony 승인은 호스트·리비전·오른쪽 구역과 경계 지문을 묶는다. 공통 Agent 경로는 여기에 탭·캐럿·표시 쪽·형식과 파일 원본 지문을 추가하고 사본으로 저장·재열기 사전 검사를 한다. 이번 실행 표적은 Jueony 승인과 래퍼를 재검수했다.

HWP·HWPX 각각의 디스크 원본에서 두 일반 구역을 합쳐 총 5쪽에서 4쪽으로 줄였다. UTF-8 원래 경계의 캐럿 주소와 화면 좌표, 경계 전후 문단, 왼쪽 용지 및 별도 용지를 가진 다음 구역과 그 페이지를 확인했다. 같은 형식으로 새 파일을 저장하고 재열었다. 취소, 다른 호스트·오른쪽 구역·오래된 검토는 변경하지 않는다. 표·각주·다단과 오른쪽 시작 문단의 책갈피는 승인과 직접 호출에서 거절되며 직접 호출 전후 대상 바이트가 같다. 한 번의 Undo/Redo, 원본 바이트와 합치기 저장본을 대조한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --test native_section_merge -- --test-threads=1 --nocapture
```

실제 Windows GNU 실행은 고정 256패치 준비 매니페스트의 패치 이름과 SHA-256을 대조하고 기존 엔진과 문서 이력 rlib를 읽기 전용으로 재사용했다. `build/nr13-a026-contract/verify.ps1`로 편집기 라이브러리와 표적만 연결했다. 원시 로그는 `build/nr13-a026-contract/windows.log`다.

최종 Windows 표적 1개 통과, 두 형식 성공, 실패 0. 제품 코드, 공통 승인 모듈과 Win32 메뉴는 변경할 필요가 없었다. Agent/Win32 실제 승인 실행과 독립 한글은 미실행이다.
