# NR-22 N034 HWPX 표 셀 인용 전송 경계

기준은 `15276f1222896905998329a23507923fd7d59c94`다. 준비 엔진 `2d33cc40da36477e` 매니페스트의 256개 패치 해시를 기준 작업트리와 비교했다. 준비 매니페스트 SHA-256은 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이다.

합성 HWPX의 한 표에서 두 셀이 모두 `47000`에 적중한다. 오른쪽 셀 승인 뒤 왼쪽 셀의 내용을 바꾸고 같은 경로에 저장한다. 기존 승인은 `SourceChanged`로 거절되어 어댑터에 전달할 데이터가 생성되지 않아야 한다. 다시 첨부하고 오른쪽 셀만 승인하면 OpenAI Responses의 Windows localhost 요청에 그 한 건만 포함되어야 한다. 수신 측은 파일명, 구역, 기준 문단, 표 컨트롤, 행, 열, 셀 문단, 바이트 범위, 발췌를 JSON 전체 비교로 검증한다. 합성 응답 수신과 파일 바이트 유지도 확인한다.

Windows GNU 환경에서 고정 준비 엔진과 동일한 오프라인 캐시로 실행한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --features model-loopback-tests approved_hwpx_cell_keeps_exact_wire_coordinates_after_source_recheck -- --include-ignored --test-threads=1 --nocapture
```

`git diff --check`는 통과했다. 확인한 루트 Windows 캐시의 엔진 라이브러리는 고정 준비본보다 앞서 있었고, 조사한 기존 빌드에서 해당 준비 ID로 컴파일된 Windows 엔진 라이브러리를 확인하지 못했다. 신규 엔진 링크, 표적 컴파일 및 루프백 실행은 보류했다. 실제 제공자, 계정, 사용자 문서는 사용하지 않았다.
