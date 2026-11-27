# NR-21 N031 · 읽기 재계획 전후 누적 예산

기준 `832b282ba936180388e1685cd2857bb2201e940c`. `DocumentReadLoop`는 호출 상한 8회, 중복 작업 거절, 읽기 후 확인으로 종료, 단계 전후의 취소와 리비전 검사를 맡는다. `ApprovedDocumentContext`는 읽기 범위를 Unicode 스칼라로 계산하고 겹친 범위를 한 번만 합산한다. 성공한 읽기는 `AwaitingAction`, 첫 일시 실패는 관찰을 보존한 `RetryPending`이다. 모델 경계에서 재계획에는 별도 승인이 필요하며, 반복 실패 또는 예산 초과는 실행을 닫는다. [로컬 양형식 실행](nr-21-n031-local-read-loop.md), [로컬 JSON 검수](nr-21-n031-local-wire.md)

정규 메뉴 1844의 선택 본문과 배치 관찰은 별도 승인 후 단일 요청이다. 중복 메뉴 호출과 업무 왕복의 검증은 이 제품 경로에 속한다. 별도로 동의한 편집의 일회성 적용·취소 영수증은 읽기 반복과 별개다. [결합 관찰](nr-21-n031-combined-observation.md), [51차 표적](nr-26-batch51-windows-preparation.md), [편집 확정 및 취소](nr-21-n031-commit-cancellation-receipt.md)

이번 회귀는 기존 HWP/HWPX 실문서 시험의 합성 플래너에서 3,999 스칼라를 읽고 503을 반환한다. 명시 재계획이 같은 관찰을 받고 한 스칼라가 겹치는 두 스칼라를 읽으면 누적은 정확히 4,000이다. 다음 새 스칼라가 `BudgetExceeded`로 거절되고, 이후 콜백 호출 없이 `Closed`가 되어야 한다. 기존 단언으로 양형식 본문·원본·Undo를 확인한다. 제품 변경은 없다.

```powershell
cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_n031_read_loop -- local_read_loop_is_bounded_and_read_only_in_both_formats --exact --nocapture
```

`git diff --check`는 통과했다. #17과 빌드 순서를 분리하기 위해 신규 회귀의 컴파일과 실행은 보류했다. 운영 제공자, 계정, 비용은 이번 확인 범위 밖이다.
