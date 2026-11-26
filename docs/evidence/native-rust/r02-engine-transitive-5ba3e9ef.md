# R02 editor-native 엔진 전이 경계

기준은 `5ba3e9efb995a4ed16b3f892270601eea11a766f`이다. 기존 직접 의존 검사와 무조건 활성화되는 로컬 래퍼 검사에 잠금된 Cargo 그래프 검사를 추가했다. 표준 검사는 `cargo metadata --offline --locked --all-features --format-version 1 --filter-platform x86_64-pc-windows-gnu`로 해석한다. 직접 선언 검사는 모든 타깃을 계속 검사한다. `-AllTargets`를 명시하면 해석 그래프도 타깃별 간선의 합집합을 감사한다.

검사는 편집기 패키지에서 출발하여 지정 경로의 `rhwp-wrap/Cargo.toml`에 해당하는 패키지 ID를 건너뛴다. 나머지 그래프에서 실제 패키지 이름이 `rhwp`인 노드에 도달하면 첫 우회 경로를 표시한다. 별칭에 의존하지 않는다. 래퍼를 거치는 경로와 우회 경로가 함께 있어도 우회를 발견한다. 그래프를 오프라인에서 해석하지 못하면 검사를 실패로 처리한다.

고정 Windows GNU Cargo 1.93.1에서 실행했다.

```powershell
pwsh -NoProfile -File scripts/test-native-prepared-engine.ps1 -Cargo $cargo `
    -PreparedManifest build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json `
    -OutputDirectory build/r02-engine-transitive/exact
```

- 래퍼 전용 제품 모형과 별칭 개발 도우미가 로컬 래퍼를 호출하는 정상 모형 통과. 준비본 변조 검사도 통과했다.
- 일반·빌드·개발과 각각의 타깃별 범위에서 별칭 직접 의존 6건 거절. 같은 6개 범위와 선택적 기능에서 별칭 전이 우회 7건 거절. 정상 래퍼 간선은 모든 우회 모형에도 유지했다.
- 후속 Windows 기본 합성 실행 종료 코드 0. Unix 전용 우회는 기본 Windows 해석에서 제외됐고 `-AllTargets`에서는 예상대로 거절됐다. `build/r02-engine-transitive/windows-fixtures.log` SHA-256 `417145431671CB7B60887C1E27AEEB881CEBC9763D99974FD80929CB612B899F`.
- #17 릴리스에 사용된 `release-888b4e2b/cargo-home`의 index와 cache를 격리 경로로 복사해 실제 Windows 해석 및 표준 `Test-NativePreparedEngine.ps1` 실행에 사용했다. 원래 저장소의 독립 준비본과 비교한 감사 결과는 종료 코드 0, sourceId `2d33cc40da36477e`, 패치 256개, 파일 2117개였다. `windows-audit.log` SHA-256 `789EB4C55005E29837BA89E77014B9DB413A6D01C20FEB237C3941888CB7984D`. 실제 Windows 해석의 `windows-graph.json` SHA-256 `8782163135DAB23954D6BFBAE1D142B2C97D10092B88C2F387D854B3467B93AC`.
- 기존 `ff812573` 릴리스 CLI를 격리 경로로 복사해 `jueony-doc --help`와 `jueony-doc inspect build/n011-character-style-e74f5567/fixtures/source.hwpx`를 실행했다. 두 명령 모두 종료 코드 0이며 inspect는 `hwpx`, 1쪽을 반환했다. CLI 진입 파일은 현재 기준과 같다. 바이너리 SHA-256 `DB004C7AC6A09EC0DD0DBECEC6B86C41088666357BF49E5F671897F9ECEAAB47`, inspect 로그 SHA-256 `2B2FF32CEF47A197C4E1DC70072E7A9CB782DC37545F454502C01D744E5EC98D`.
- 실제 편집기의 선택적 전체 타깃 감사는 캐시에 `crunchy 0.2.4` 아카이브가 없어 이전 실행에서 완료하지 못했다. Windows 표준 감사는 같은 오프라인 캐시에서 통과했다.

공개 raw 타입 금지는 [별도 R02/R04 facade 소비자 검사](r02-r04-native-document-facade-456e0ff6.md)의 기존 근거를 따른다. Cargo 그래프 검사로 공개 API 시그니처를 판단할 수 없다. 앱·엔진 소스와 공개 타입은 변경 없이 유지했고 Rust 빌드와 외부 네트워크는 실행하지 않았다.
