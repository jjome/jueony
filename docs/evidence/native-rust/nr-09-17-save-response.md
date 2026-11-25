# NR-09 / NR-17 73쪽 저장 반환 계측

제품 기준은 로컬 `60bbf9906dd7527616fc995d59b880a5834b6f1b`이다. [이전 G127 합성 시료](nr-19-19c809bd-g127-phases.md)를 읽기 전용 입력으로 사용한다.

| 형식 | 입력 바이트 | SHA-256 |
| --- | ---: | --- |
| HWP | 16896 | `b1456ea500e6bfba439f826d952986f7a3359028161b1405fa674f217f960a7a` |
| HWPX | 10525 | `8789fc18599ce4c5c12cb51f0a98fdf506e51caab51dc7318f29c2f9daf021cf` |

[프로브](nr-09-17-save-response-probe.rs)는 같은 프로세스의 동일한 제품 서비스에서 `save_document` 반환과 `save_document_with_automatic_history` 반환을 비교한다. 매번 같은 원본에서 생성한 새 바인딩을 사용한다. 파일 열기, 73쪽 확인, 저장 뒤 다시 열기, Git 스냅샷의 원시 출력 대조와 pack 대기는 계측 구간 밖이다. 측정 대상은 편집 없이 같은 형식으로 재인코딩한 저장이며, 이력 경로는 신규 문서 ID 등록을 포함한다. 새 프로필과 초기화된 빈 저장소를 사용한다. 첫 쌍은 별도 기록하고, 이어지는 웜 5쌍은 순서를 교대한다. HWP와 HWPX의 첫 호출 순서도 바꾼다. OS 파일 캐시를 비우지 않는다. 이는 GUI, 기존 문서 ID의 반복 저장 또는 OS 콜드 캐시의 시간 측정과 다르다.

비동기 검증은 별도 표본이다. 실제 pack 작업자가 사용하는 잠금을 프로브가 보유한 채 업무 이력 저장을 두 번 호출한다. 저장이 새 pack 색인의 게시 전에 반환하는지 확인하고, 잠금을 해제한 뒤 두 새 색인이 실제로 나타나는지 검사한다. 잠금 대기 중에도 저장이 완료됨을 검증하며, 압축과의 물리적인 CPU 동시 실행을 계측하지 않는다.

[빌드 스크립트](nr-09-17-save-response-build.ps1)는 888b4e2b 릴리스 캐시의 Cargo lock과 변경 없는 고정 엔진의 준비 지문을 검증한다. Windows GNU 1.93.1에서 캐시의 외부 의존성만 읽고, 변경된 이력·편집기 라이브러리만 현재 소스로 만들 수 있다. 새 제품 전체 링크는 수행하지 않는다. [실행기](nr-09-17-save-response-run.ps1)는 동일 입력 SHA-256, 빈 PATH, 새 합성 프로필, 호스트 컴파일 프로세스와 여유 메모리를 확인한다.

## 관찰된 사전 검사

제품 소스와 하니스의 Windows GNU 메타데이터 컴파일은 통과했다. 첫 실행기 사전 검사는 원본 두 해시를 확인했으며 CPU 46%, 가용 메모리 1,276,500 KiB, 컴파일 관련 프로세스 4개를 기록했다. 이 조건에서 새 실행 파일 링크와 시간 수집은 시작하지 않았다.

| 무시 경로의 로컬 로그 | SHA-256 |
| --- | --- |
| `build/nr17-save-response/metadata.log` | `4546ecdbc41af4ecf28da85c172d92cbf288b2b5466ebefe10d8d58be55c7042` |
| `build/nr17-save-response/preflight/inputs.jsonl` | `f2ba2edd115771d9f688c4de87ecfb619c972abf300f9eccab659c676f783cef` |
| `build/nr17-save-response/preflight/load.jsonl` | `0bfd22e095ae4c8bfa46b2ff15a873abb06b31a859fd2dc69499a5e33293addd` |

## 계측 상태와 재개

호스트 대기 2분 동안 10초 간격 표본 12개에서 빌드가 매번 1–3개였다. 가용 메모리 범위는 1,697,188–4,683,452 KiB였다. `build/nr17-save-response/host-wait.jsonl` SHA-256은 `3b1a2b9257fd2d8e082387542ff9ea1c3260ba4f6e639608100bb06875165a15`다. 외부 빌드가 없는 시점이 없어 프로브 실행은 0회였다. 콜드·웜 시간 범위, 출력 재열기, pack 잠금 동시 저장은 미검증이다.

기존 의존성은 작업트리 `c923/jueony/build/nr25/release-888b4e2b`, 합성 파일 두 개는 `79ef/jueony/build/rhwp-wrap/g127-sparse-c214161a`에 보존되어 있다. 환경 조건을 만족하면 [빌드 스크립트](nr-09-17-save-response-build.ps1)에 릴리스 캐시, 기존 `.tools` 및 새 무시 경로를 전달한다. 메타데이터 검사만 재현할 때는 `-MetadataOnly`를 붙인다. 좁은 링크에 성공하면 [실행기](nr-09-17-save-response-run.ps1)에 생성된 `probe.exe`, `73-pages-hwp.hwp`, `73-pages-hwpx.hwpx`, 새 출력 경로를 전달한다. 원시 결과와 샘플별 크기는 `samples.log`에 기록된다.
