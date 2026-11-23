# NR-12 중첩 표의 행 안 병합·분할

G132의 래퍼 범위다. 바깥 표의 셀 문단에 직접 들어 있는 중첩 표를 조회하고, 안쪽 표의 한 행에서 인접 열을 병합하거나 근거가 있는 열 경계로 분할한다. 안쪽 표에서 의도한 영역의 줄 배치 재계산을 허용한다. 바깥 표, 다른 셀, 본문과 리소스 모델은 편집 전과 대조한다.

Windows 표적 검사 1건 통과. HTML 가져오기로 두 열의 너비가 다른 중첩 표를 생성했다. HWP와 HWPX를 각각 재열어 병합된 폭과 문단을 확인했다. 다시 분할하고 저장한 결과에서 두 열의 원래 폭, 주 셀 문단과 새 빈 셀, 안쪽 둘째 행, 바깥 셀 및 다음 본문을 확인했다. 병합 범위 안의 비주 위치를 나누려고 하면 두 저장 바이트가 보존됐다.

```powershell
cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/table-spans-qa --test table_nested
```

캐시 검사 명령과 출력은 `build/rhwp-wrap/table-spans-cached/VerifyNested.ps1`과 `build/rhwp-wrap/table-spans-cached/table-nested.log`에 있다. 직접 한 단계 중첩을 검증했다. 다단계 경로, Windows 편집기 UI와 한글 비교는 별도다.
