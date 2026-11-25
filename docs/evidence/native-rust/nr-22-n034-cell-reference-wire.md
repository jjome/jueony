# NR-22 N034 HWPX 표 셀 인용 전송 경계

기준은 `15276f1222896905998329a23507923fd7d59c94`다. 준비 엔진 `2d33cc40da36477e` 매니페스트의 256개 패치 해시를 기준 작업트리와 비교했다. 준비 매니페스트 SHA-256은 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이다.

합성 HWPX의 한 표에서 두 셀이 모두 `47000`에 적중한다. 오른쪽 셀 승인 뒤 왼쪽 셀의 내용을 바꾸고 같은 경로에 저장한다. 기존 승인은 `SourceChanged`로 거절되어 어댑터에 전달할 데이터가 생성되지 않아야 한다. 다시 첨부하고 오른쪽 셀만 승인하면 OpenAI Responses의 Windows localhost 요청에 그 한 건만 포함되어야 한다. 수신 측은 파일명, 구역, 기준 문단, 표 컨트롤, 행, 열, 셀 문단, 바이트 범위, 발췌를 JSON 전체 비교로 검증한다. 합성 응답 수신과 파일 바이트 유지도 확인한다.

Windows GNU 환경에서 고정 준비 엔진과 동일한 오프라인 캐시로 실행한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --features model-loopback-tests approved_hwpx_cell_keeps_exact_wire_coordinates_after_source_recheck -- --include-ignored --test-threads=1 --nocapture
```

`be387a389a0dea54585309b2c4bf4a66b5b93053`에서 `git diff --check` 및 Windows localhost 테스트 한 건이 통과했다. 결과는 1건 성공, 0건 실패, 197건 필터링, 0.08초였다.

릴리스 캐시 `package-27e4b1bc`의 빌드 영수증에서 준비 ID `2d33cc40da36477e`, 패치 256개, Windows GNU 대상, 잠금 파일 SHA-256 `ce688d31123ecae009961bb2eb3fe9ce3129e3f988acd091bad4992c0e4ec9ef` 일치를 확인했다. 캐시 준비 매니페스트의 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`이고, 해당 릴리스 검증 로그에는 엔진 파일 2,118개와 패치 256개 검증이 기록되어 있다. 가용 물리 메모리 6,688,852 KiB를 확인한 뒤, Rust 1.93.1에서 캐시의 `librhwp_wrap-dc7cb070e701d9e9.rlib`와 기존 의존성을 사용해 `--test`, `feature="model-loopback-tests"`, `-Ccodegen-units=1`로 테스트 바이너리만 링크했다.

실행은 `build/n034-cell-wire/cell-wire.exe approved_hwpx_cell_keeps_exact_wire_coordinates_after_source_recheck --include-ignored --test-threads=1 --nocapture`로 했고, 출력은 같은 디렉터리의 `test.log`에 저장했다. 새 엔진 빌드나 전체 앱 빌드는 실행하지 않았다. 실제 제공자, 계정, 사용자 문서는 사용하지 않았다.
