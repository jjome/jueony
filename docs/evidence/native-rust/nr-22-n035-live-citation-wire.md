# NR-22 N035 · 실시간 갱신 인용의 1819 전송

기준 `2bbd59c1d972d1025d1bb80e8b35864cc162cd37`. 실제 Win32 편집기와 폐기용 업무 프로필에서 메뉴 `1819`로 로컬 텍스트 요청을 연다. 연결 폴더의 HWP·HWPX·XLSX를 함께 선택한다. 첫 검색에 최신 문자열은 HWP·HWPX에서만 나타난다. 검색창이 열린 채로 XLSX의 길이와 수정 시각을 보존해 C1의 값을 교체하고, 선택 HWPX를 삭제하고, 미선택 HWP를 다른 이름으로 추가한다.

하니스는 감시 힌트와 작업자 완료 타이머만 구동한다. 수동 검색과 5초 폴링 없이 남은 HWP와 새 XLSX 셀로 결과가 갱신돼야 한다. 이전 선택이 철회된 뒤 새 XLSX 행을 선택하고 기존 발췌 승인 창에서 정확한 C1 값을 확인한다. 실제 WinHTTP의 합성 `127.0.0.1` 요청에서 모델, 비스트리밍 옵션, 사용자 질문과 인용 데이터만 허용한다. 인용 데이터는 표시명, 시트·셀, UTF-8 범위, 최신 값의 정확한 JSON으로 비교한다. 옛 값, 삭제한 자료, 미선택 자료, 경로, 신뢰 역할 필드와 인증 헤더는 이 요청에서 제외된다.

이전 값의 승인 중 갱신, 같은 바이트의 다른 파일로 교체, 다른 채팅 전환, 연결 철회는 각각 별도 로컬 리스너에서 연결이 생기지 않아야 한다. 성공 응답은 텍스트 결과이며 열린 문서 버전과 바이트를 확인한다. 이 표적은 로컬 텍스트 전송의 인용 경계에 한정한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- native_local_observer_citation_sends_only_refreshed_excel_cell --ignored --test-threads=1 --nocapture
```

Windows 제품 테스트 바이너리의 새 링크 1회와 실제 격리 HWND 전송 표적 1건이 통과했다. 1819의 승인된 새 인용은 연결 1건, 이전값 승인·동일 바이트 교체·채팅 전환·철회는 각각 연결 0건이다. 기존 공용 검색 하니스의 세 파일 자동 갱신·수동 복구도 같은 바이너리에서 1건 통과했다. 제품 동작은 수정하지 않았다. 로컬 텍스트 요청과 기존 인용 승인 연결은 이 범위에서 완료로 판단한다. 별도 Agent 도구 호출·자동 적용과 실제 모델은 이 시험에서 실행하지 않았다.

- `build/nr22-n035-live-citation/live-citation-run.log` SHA-256 `156c2b058ba268c3c2561621cd34390de31c2c5be10fedb3f8eb1993e25ee398`
- `build/nr22-n035-live-citation/driver-regression.log` SHA-256 `6efd7eb7e92c11d084be9c2d58908cdf66a22a43831a2acfac928e49ad634809`
