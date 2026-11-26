# NR-23/G088 중간 구역 용지 기록·재생 표적

기준은 `4466436af`다. 현재 구역의 용지는 기존 스키마 2, 단색 배경은 스키마 5, 고정 단 전환은 스키마 23을 사용한다. 용지 레시피는 기록된 구역 인덱스와 그 구역의 이전 용지 값이 모두 일치해야 재생 승인을 열 수 있다. 애플리케이션에서 현재 업무 리비전, 활성 구역, 문서 버전과 기존 승인 경계를 확인한다. 이번에는 스키마와 제품 코드 변경 없이 기존 용지 기록의 세 구역 회귀를 준비했다.

신규 표적은 합성 HWP/HWPX의 세 구역에서 두 번째 구역에만 왼쪽 여백을 설정한다. 앞과 가운데의 초기 용지가 같아도 앞 구역 선택을 거절한다. 두 업무의 동명 정의를 격리하고 문서 버전이 바뀐 승인을 거절한다. 게시 실패 때 사본 바이트 및 Undo 상태를 보존한다. 정상 기록은 스키마 2로 저장하고 다른 파일에 재생한 뒤 같은 형식으로 다시 연다. 이때 앞뒤 구역 용지와 쪽 조판, 세 구역 원문, 원본 파일과 기록 바이트, 한 번 Undo를 대조한다.

```powershell
cargo test --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --test native_section_break -- --exact g088_middle_section_paper_recording_preserves_both_neighbors --nocapture
```

#17 링크 작업에 맞춰 이 후보에서 새 Rust/GUI 빌드 또는 새 테스트 실행은 시작하지 않았다. 검사 결과는 소스 검토 및 `git diff --check`에 한정된다. 경량 표적은 기존 고정 엔진과 캐시로 링크가 가능한 시점에 위 필터로 실행할 수 있다.

정규 Cargo 명령이 앱 바이너리도 만들면 기존 오프라인 캐시에만 연결하는 소형 러너를 사용한다. 격리 작업트리의 `build/rhwp-wrap/nr23-g088-columns/g088-middle-section-paper.ps1`을 준비했다. 정확한 기준 소스에서 같은 디렉터리의 기존 `wrapper.ps1`과 `n038-compat-lib.ps1`로 만든 두 rlib을 사용하며 GUI는 링크하지 않는다. 이 스크립트도 이번에는 실행하지 않았다.

## 후속 실행 결과

#17의 9차 검수 후보 038ab56c9가 단일 링크를 완료하고 표적을 실행했다는 보고를 확인했다. 새 Rust/Cargo/링커 프로세스가 없는 상태에서 Windows GNU Rust 1.93.1과 검증된 256패치 엔진 2d33cc40da36477e의 기존 의존성 캐시를 읽기 전용으로 재사용했다. GUI 링크는 시작하지 않았다.

래퍼 빌드는 종료 0이었다. 첫 라이브러리 빌드는 캐시의 체크 전용 지문을 골라 링크 의존성의 최적화된 MIR이 없어 종료 1이었다. 이때 테스트는 시작되지 않았다. 링크 가능한 캐시 지문 6ea1aa7c3f703981을 고정해 라이브러리를 순차 재빌드한 결과 종료 0이었다. 시험 코드와 초기 상태는 수정하지 않았다.

`g088-middle-section-paper.exe --exact g088_middle_section_paper_recording_preserves_both_neighbors --nocapture`는 종료 0, 1건 통과, 실패 0건, 0.32초였다. HWP와 HWPX 모두에서 같은 초기 용지의 앞 구역 선택 및 늦은 승인 거절, 업무별 동명 정의 격리, 게시 실패 원복과 미생성 Undo, 가운데 구역 재생과 재열기, 앞뒤 조판·원본/기록 바이트 보존 및 한 번 Undo를 확인했다. 로그는 위 격리 경로의 `g088-middle-section-paper.log`, 각 단계 종료 코드는 `g088-middle-section-readiness.log`에 있다.
실행 파일 SHA-256 값은 707137543672ee852e28bb93d268689733bbb8ca3e94531f2dc8139c133fb0d6 이며 원시 로그 SHA-256 값은 3118deb68b4aab55c800521c30ec141fca11602adc3e2780e134fb4ad74791ca 이다.
