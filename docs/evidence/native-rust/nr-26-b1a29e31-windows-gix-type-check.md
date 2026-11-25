# NR-26 b1a29e31 Windows Gitoxide 통합 타입 검사

제품 `b1a29e311ecf29f61d0a6b0fee7ffbc1477efb60`, 트리 `6205ca3db6a2c97409d5ba8d3a056c9c067946d6`. 분리 아카이브의 커밋 ID 및 SHA-256 `bb0b8be7ed91772f9ac2e601bc773b6334fbbacedcef909f83638045bf9cc529`를 확인했다. Cargo.lock SHA-256은 `9be2153656b263dcbf8188ba988a283fa9b1a449617bccc0bb2addce0bd75332`다. 기존 256패치 준비 엔진 `2d33cc40da36477e`의 입력과 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`가 일치했다.

Windows GNU Rust/Cargo 1.93.1에서 고정 스냅샷의 `apps/editor-native/Cargo.toml`과 기존 9a797b58 전용 Cargo 출력 캐시로 아래를 실행했다.

~~~powershell
cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --all-targets
~~~

| 실행 | 결과 | 원시 로그 SHA-256 |
| --- | --- | --- |
| 기존 공용 도구 오프라인 캐시 | 종료 101. crates.io 오프라인 인덱스에 `gix`가 없어 해석 단계 중단. 요구 경로 `apps/editor-native/document-history-gix/Cargo.toml:9`, 버전 0.87.1 | 23f9d5dc76820c261919d756121b4df05717cc56643a7556301c80dc25902590 |
| 전용 오프라인 캐시 | **종료 0**. `gix 0.87.1` 및 `jueony-document-history-gix`, 앱 전체 타깃 타입 검사 완료. 컴파일러 경고 있음 | 794a71fbb46ba81451bdaefe64c2bb3b2460459e76918e017f8ba1106a134267 |

재실행의 전용 캐시는 기존 NR-17 gix 합성 검수 캐시와 준비 도구 캐시에서 Cargo.lock 지문이 맞는 아카이브와 해당 인덱스 항목을 읽어 구성했다. 311개 잠금 항목 중 305개의 아카이브와 인덱스를 확보했다. 나머지 6개는 인덱스만 확보했고 이번 Windows 명령은 해당 아카이브 없이 종료 0이었다. 기존 캐시·소스·로그는 덮어쓰지 않았다. 네트워크 다운로드, 대형 링크 및 런타임 검수는 수행하지 않았다.

첫 저장, 수정 금지, 연결 검색 및 비교 명령을 포함하는 앱 타깃에서 새 타입 오류가 관찰되지 않았다. 이는 타입 검사 결과다. 저장·복구·버전 비교·정규 설치와 실환경 동작은 별도 검수 대상이다.

`build/task17/b1a29e31`에서 `prepare-cache.ps1`, `cache-prepared.log`, `run-with-local-cache.ps1 -Mode check`와 두 실행의 `command.json`, `output.log`, `result.json`을 보관했다. 최초 실행은 `check-1772e636-3b92-4836-a200-fe2b0b794be5`, 최종 실행은 `check-cd3dfd7b-e55d-4018-839f-a1e8633c75e3`이다.
