# NR-12 G132 중첩 표 재병합 사전 거절

기준은 `2bb4835e35dc967dd46975e2cc9a060a47b8b53a`이다. 기존 G132 메뉴 증거의 합성 중첩 표와 같은 공개 편집 포트를 사용했다. 이미 병합된 한 행의 동일 범위를 다시 요청하면 일반 표 모델의 병합 검사는 통과하지만 중첩 표 reshape 명령은 병합된 셀을 받지 않는다. 래퍼의 공통 계획 단계에서 병합 범위의 모든 좌표가 정확한 1×1 셀 시작점인지 검사해 기능 사용 가능 여부와 직접 편집 거절을 일치시켰다. 분할 경로와 공유 메뉴·창은 그대로다.

Windows GNU 기존 캐시에서 다음 오프라인 표적을 실행했다.

```powershell
cargo test --release --offline --locked -j 1 --config 'profile.release.opt-level=0' --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_nested_span_boundary -- --nocapture
```

수정본 1/1 통과. HWP와 HWPX에서 병합 후 사본 재열기, 재병합 거절과 원본·Undo 기록 보존, 분할 후 사본 재열기 및 병합·분할 각 한 번의 Undo를 확인했다. 저장 직후와 재열기 사이 세로 배치의 전체 일치를 처음 가정했으나 저장 형식에서 재조판되는 좌표 차이를 관찰했다. 재열기 비교는 구조의 셀 너비와 문단으로 좁혔고 같은 세션의 Undo 및 거절에는 전체 페이지 배치 비교를 유지했다.

로그는 `build/rhwp-wrap/a042-ai/g132-nested-span.log`에 있다. 공유 Win32 메뉴 재실행, 전체 Cargo와 독립 한컴 한글 비교는 미실행이다.

래퍼 수정만 제외한 기준에서는 첫 HWP 재열기에서 사전 검사가 재병합 가능을 반환해 동일 테스트가 예상대로 실패했다. 기준 재현 로그는 `build/rhwp-wrap/a042-ai/g132-baseline.log`다. 준비 엔진 `2d33cc40da36477e`와 로컬 캐시를 두 실행에 동일하게 사용했다.
