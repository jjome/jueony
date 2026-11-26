# R02 editor-native 엔진 전이 경계

기준은 `5ba3e9efb995a4ed16b3f892270601eea11a766f`이다. 기존 직접 의존 검사와 무조건 활성화되는 로컬 래퍼 검사에 잠금된 Cargo 그래프 검사를 추가했다. 그래프는 `cargo metadata --offline --locked --all-features --format-version 1`로 해석한다. 타깃 필터를 지정하지 않으므로 타깃별 간선을 포함한 합집합을 조사한다. 현재 OS에서 동시에 빌드되는 경로를 판정하는 용도와는 범위가 다르다.

검사는 편집기 패키지에서 출발하여 지정 경로의 `rhwp-wrap/Cargo.toml`에 해당하는 패키지 ID를 건너뛴다. 나머지 그래프에서 실제 패키지 이름이 `rhwp`인 노드에 도달하면 첫 우회 경로를 표시한다. 별칭에 의존하지 않는다. 래퍼를 거치는 경로와 우회 경로가 함께 있어도 우회를 발견한다. 그래프를 오프라인에서 해석하지 못하면 검사를 실패로 처리한다.

고정 Windows GNU Cargo 1.93.1에서 실행했다.

```powershell
pwsh -NoProfile -File scripts/test-native-prepared-engine.ps1 -Cargo $cargo `
    -PreparedManifest build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json `
    -OutputDirectory build/r02-engine-transitive/exact
```

- 래퍼 전용 제품 모형과 별칭 개발 도우미가 로컬 래퍼를 호출하는 정상 모형 통과. 준비본 변조 검사도 통과했다.
- 일반·빌드·개발과 각각의 타깃별 범위에서 별칭 직접 의존 6건 거절. 같은 6개 범위와 선택적 기능에서 별칭 전이 우회 7건 거절. 정상 래퍼 간선은 모든 우회 모형에도 유지했다.
- 합성 실행 종료 코드 0. 원본 로그 `build/r02-engine-transitive/exact.log` SHA-256 `EF8AB11EE12E80B488152F791EECF70FD1934A02947161E9AD23B31C133162C1`.
- 실제 편집기 잠금 그래프는 로컬 캐시에서 `crunchy 0.2.4` 아카이브가 없어 오프라인 해석을 완료하지 못했다. 실제 그래프 판정에는 타깃 전체의 잠금 의존성을 갖춘 오프라인 캐시가 필요하다.

공개 raw 타입 금지는 [별도 R02/R04 facade 소비자 검사](r02-r04-native-document-facade-456e0ff6.md)의 기존 근거를 따른다. Cargo 그래프 검사로 공개 API 시그니처를 판단할 수 없다. 앱·엔진 소스와 공개 타입은 변경 없이 유지했고 Rust 빌드와 외부 네트워크는 실행하지 않았다.
