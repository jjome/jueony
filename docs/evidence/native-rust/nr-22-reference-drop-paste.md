# NR-22 G009 — 임시 참고 파일 드롭과 붙여넣기

기준은 `f9f2639df4c3726ee1ebd09d2b4ac774da92c226`이다. AI 참고 자료 선택 창에 HWP, HWPX, TXT 또는 MD 파일 한 개를 놓거나, 탐색기에서 파일을 복사하고 **파일 붙여넣기**를 누른다. 여러 경로, 지원하지 않는 확장자, 상대 경로와 파일 목록이 아닌 클립보드 형식은 선택 창에서 거절한다. 정상 입력은 기존 파일 선택과 동일한 인용 검색·미리보기·명시 승인 절차를 거친다. 전송 직전에 기존 업무·채팅·원문 지문 검사가 적용된다.

Win32 테스트는 합성 HWP/HWPX/TXT/MD에서 같은 발췌를 선택하고 로컬 루프백에서 정확한 본문만 수신했는지 확인한다. 여러 파일, 미지원 확장자, 원문 교체, 채팅 및 업무 전환, 검색 창 닫기, 승인 취소 시 요청 작업이 생성되지 않는지 확인한다. 드롭 테스트는 합성 HDROP을 실제 선택 창에 `WM_DROPFILES`로 보낸다. 합성 붙여넣기 테스트는 Win32 메모리로 만든 HDROP을 테스트 전용 입력으로 제공하고 실제 선택 창의 버튼 명령을 보낸다. HDROP 해석과 창 동작을 검증하며 클립보드 열기·읽기는 실행하지 않는다. OS 클립보드 회귀는 전용 비대화형 창 스테이션에 합성 `CF_HDROP`을 쓰도록 구성했다. 이 실행 환경에서는 `CreateWindowStationW`가 `0x80070005`로 실패해 OS 클립보드 단계에 진입하지 못했다. 물리 마우스 드래그와 탐색기에서 앱으로 이어지는 시스템 클립보드 교환은 별도 Windows 대화형 수동 검사 항목이다.

## 재현

준비한 고정 엔진, Windows GNU 도구와 오프라인 의존성 캐시를 사용한다. `TEMP`, `TMP`, `APPDATA`, `LOCALAPPDATA`에는 워크트리의 무시된 테스트 디렉터리를 각각 지정한다.

```powershell
cargo test --locked --offline -j 1 --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --target-dir build/nr22-drop/target `
  --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests `
  temporary_reference_test::native_ -- --include-ignored --skip native_pasted_reference_ --test-threads=1 --nocapture
```

전용 스테이션을 만들 수 있는 Windows 환경에서 `native_pasted_reference_dispatch`를 단독 실행하면 Win32 클립보드 API를 검증할 수 있다. 외부 서비스, 실제 프로필, 실제 사용자 클립보드는 검사에 사용하지 않았다.
## 실행 결과

Windows GNU Rust 1.93.1에서 이전 엔진 매니페스트의 패치 SHA-256 253개를 대조했다. 워크트리에 복사한 엔진에 현재 기준의 `native-preview-cached-page-tree.patch`를 적용하고 캐시 의존성으로 Windows 대상 테스트 바이너리를 빌드했다. 파일 선택 10개, 드롭 11개, 합성 붙여넣기 11개 시나리오가 통과했다. 세 경로에서 네 파일 형식의 정확한 승인 발췌가 로컬 루프백 DTO에 들어갔다. 거절 사례에서는 전송 작업이 생성되지 않았다.

| 로그 (`build/nr22-drop`) | 결과 | SHA-256 |
| --- | --- | --- |
| `native_folderless_reference_dispatch.log` | PASS | `050266111B05954AF872D9FD1ABD48A1EE4DBC19FBF2189D5BA5B2CE0BCFFF78` |
| `native_dropped_reference_dispatch.log` | PASS | `A9E0DC67DEFEA06E0DC624550990CD69F4E3CB8A2BFAE00DCA75E302804E4D56` |
| `native_synthetic_pasted_reference_dispatch.log` | PASS | `50113E3B85FC7BC8BB37A92081AD68528E7DD52456F872B9E15EFAC148058537` |
| `native_pasted_reference_dispatch_blocked.log` | 창 스테이션 생성 거절 | `617E3752B99C065027D6EE84E760A5E009B1F27B1680E7CAD3C536684FFEBC7F` |
