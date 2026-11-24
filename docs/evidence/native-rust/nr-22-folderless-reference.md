# G009·G010 폴더 없는 임시 참고 파일

기준은 `86798a66e981a9f527b99ab66ff2c1918e5ed69a`다. 활성 업무와 채팅의 ‘참고 자료와 AI 요청’ 메뉴에서 ‘임시 참고 파일 선택’을 누르면 연결 폴더 없이 HWP·HWPX·TXT·MD 파일 한 개를 고를 수 있다. 파일 선택은 Windows 최근 파일에 추가하지 않는다. 첨부는 해당 요청이 소유하며, 후속 요청에서 다시 선택해야 한다.

HWP·HWPX는 기존 원문 위치와 인용 계약을 사용한다. TXT·MD는 UTF-8 원문을 그대로 검색하며 첫 BOM과 줄 끝 구분 문자는 인용 범위에서 제외한다. 빈 줄을 포함한 줄 인덱스를 기존 본문 문단 위치 계약의 0구역 문단으로 표현한다. Markdown 조판은 적용하지 않는다. 명시 선택한 발췌 한 건만 기존 승인 창에 표시한다. 확인 뒤 업무 상태, 채팅, 모델·목적지와 파일 SHA-256을 재검사한다.

격리 Windows 데스크톱의 `native_folderless_reference_dispatch`는 실제 파일 선택 창과 승인 창을 합성 파일로 구동한다. 네 형식의 단일 발췌가 로컬 루프백 JSON과 일치하는지 검사한다. 파일 선택 취소, 검색 창 닫기, 확인 취소, 원본 교체, 채팅·업무 전환 뒤에는 작업자가 시작되지 않아야 한다. 기존 혼합 PDF·DOCX·XLSX와 판본·근거 부족 회귀도 별도 필터로 실행한다.

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_folderless_reference_dispatch -- --include-ignored --test-threads=1
```

드래그·붙여넣기, OCR, 외부 서비스와 실제 사용자 프로필은 이 검사에 사용하지 않는다.

Windows GNU Rust 1.93.1에서 기존 준비 엔진의 패치 SHA-256 253개를 검증하고, 기준에 추가된 `native-preview-cached-page-tree.patch` 하나를 worktree 내부 복사본에 적용했다. 엔진·래퍼·라이브러리·편집기 테스트를 로컬 캐시로 컴파일했다. 세 테스트가 모두 통과했다. 폴더 없는 첨부 테스트는 네 형식의 승인 송신과 MD의 차단 사례 여섯 개를 확인했다.

| 로그, `build/rhwp-wrap/nr22-folderless-run` | SHA-256 |
| --- | --- |
| `native_folderless_reference_dispatch.log` | `59f749b5fba7bb7f39379f01d01364bd1c37697e288ea9556838c743f38f8243` |
| `native_ranked_office_reference_dispatch.log` | `30f9e92212637cba5578d4a35b7938a089d0971b379270c78bf8d7029f112f3b` |
| `native_version_conflict_and_insufficient_evidence.log` | `e0d2ce7ce60685b93f437b6959678dd4dd2e54f8b8e86c85ce940231c91205f3` |
