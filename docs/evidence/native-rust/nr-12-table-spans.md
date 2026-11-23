# NR-12 한 쪽 표 병합과 증거 격자 분할

## 확인 범위

- A005, G051. 평면 표의 사각형을 병합하고 비어 있지 않은 셀의 문단을 행 우선 순서로 유지한다.
- A047. 분할 축의 기존 폭과 높이를 남아 있는 단일 셀로 확인한다. 분할 뒤 내용은 주 셀에 남고 생성된 셀은 빈 문단을 가진다.
- HWP와 HWPX의 인코딩 및 재열기 뒤에 본문, 굵게 서식, 셀 문단, 표 격자와 주변 셀을 확인했다. 체크포인트를 복원했을 때 원래 양형식 바이트와 일치했다. 이미 병합된 격자에서 겹치는 병합 및 주 셀이 아닌 위치를 분할하려는 요청은 양형식 바이트를 그대로 유지했다.

## 검사

- Windows GNU Rust 1.93.1에서 캐시된 rhwp와 의존성을 연결해 이 worktree의 래퍼와 테스트를 다시 컴파일했다. `table_spans.exe --nocapture` 결과는 2건 통과다. 실행 스크립트와 출력은 `build/rhwp-wrap/table-spans-cached/Verify.ps1`과 `build/rhwp-wrap/table-spans-cached/verification.log`에 있다.
- 준비 엔진 기준 리비전은 `1a76570e833917d15817415a53c09ad61ab3203f`, 소스 ID는 `1bf746d86ab660f6`이다. 체크아웃의 253개 패치 해시와 소스 ID를 대조했다. 복사한 매니페스트의 SHA-256은 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`다.
- 준비 엔진 및 Windows GNU 도구 환경에서 다시 실행할 수 있다.

```powershell
cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/table-spans-qa --test table_spans
```

## 남은 검사

비균등 치수의 외부 문서, 다중 병합 격자, 중첩 표, 실제 저장 UI 및 한글 독립 재열기는 후속 범위다. 이 단계의 저장 검사는 래퍼에서 인코딩한 바이트를 새 문서로 여는 경로를 사용했다.
