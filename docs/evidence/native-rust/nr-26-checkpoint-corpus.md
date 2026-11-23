# NR-26 기존 체크포인트 합성 코퍼스

작업 17 세 번째 점검 · R15, N041, N042 · 2026-11-24

`8130bd3d`의 기존 Windows x64 패키지에 포함된 `jueony-doc.exe`를 사용했다. CLI SHA-256은 `146efaa2dad0875572d02ceda6e6beba091e45e0ff83c2de7d18a830acb1e473`이다. 워크트리의 개발 빌드는 합성 원본 생성에 사용했다. 아래 표의 기대값은 검수 실행기에 들어 있으며, 표와 머리말은 같은 두 쪽 파일을 사용한다.

| 색인 | HWP·HWPX 기대값 | 관찰 |
| --- | --- | --- |
| 빈 문서 | A4 1쪽, 표·셀·선택 가능한 텍스트 0개 | 통과. PNG가 같았고 육안 검사에서도 빈 페이지였다. |
| 표 | A4 2쪽, 2쪽에 표 1개와 셀 4개, 셀마다 다른 텍스트 표식 | 통과 |
| 그림 | A4 1쪽, 별도 텍스트 없음, 빈 대조군과 다른 96 DPI 렌더링 | 통과. 두 형식의 렌더링이 같았고 빨강·파랑 그림을 육안으로 확인했다. 생성기는 재열기에서 PNG 원본 바이트와 64×32 DIP 크기도 확인했다. |
| 머리말 | A4 양쪽에 `Bravo`가 한 번씩 나타남 | 통과 |
| 첫 줄 들여쓰기 | 같은 A4 대조군 대비 첫 쪽의 제목 표식 `Alpha`가 오른쪽으로 24pt 이동 | 양쪽 모두 158.360pt에서 182.360pt로 이동했다. |

각 형식의 첫 PDF 생성 뒤 같은 경로로 다시 내보내기를 요청했다. 체크포인트가 모두 거절했고 모든 기존 PDF, 8개 입력과 체크포인트 CLI의 SHA-256이 유지됐다. 원본 지문은 검사 예외가 발생했을 때도 다시 대조한다. 최종 `build/task17/corpus-final/release-corpus.json`은 `AUTOMATED_PASS`이며 SHA-256은 `27b97bc032e6c805c2c2301a1e3cace048edfaa27e410bde02764e220e255386`이다. `cli.stderr.log`에는 이전 검수에서 관찰한 `D2Coding` 대체 글꼴 경고가 남았다.

첫 대조 실험에서는 기본 문단 스타일에 들여쓰기 속성만 추가해 기존 줄 배치 캐시가 남은 파일을 검사했다. 두 형식 모두 변위 0pt를 기록했고 실행기는 결과 JSON을 쓴 뒤 실패로 끝났다. 이 실험의 SHA-256은 `ed0354f77c88c11b05c6e5de01841bfbee129e6369ba2ebbd16163fbd7cb0c8d`다. 재현 입력 생성기는 제목 전용 스타일을 복제해 들여쓰기를 2400 HWPUNIT으로 바꾸고, 0 들여쓰기에서 만들어진 제목의 줄 배치 캐시를 제거한다. 문단 스타일 편집이나 기존 배치 캐시 갱신은 별도 검사 범위다.

## 재현

[기존 A4 생성 절차](nr-08-nr-26-authoring-pair.md)에 따라 `build/task17/a4`를 만든다. `$checkpointCli`는 비교할 기존 체크포인트의 CLI 경로다. 검수 전에 별도로 보관한 지문을 `$expectedCliHash`로 지정한다. Poppler 경로와 Windows GNU 환경은 기존 A4 검사와 같다.

```powershell
& ./scripts/New-NativeIndentFixture.ps1 -SourceHwpx build/task17/a4/a4.hwpx `
  -NewHwpx build/task17/indent-title-only.hwpx
cargo run --locked --offline --jobs 2 --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --target-dir build/task17/target `
  --example release_fixture_assets -- build/task17/assets-title-only build/task17/indent-title-only.hwpx
& ./scripts/Verify-NativeReleaseCorpus.ps1 -Cli $checkpointCli -ExpectedCliSha256 $expectedCliHash `
  -AuthoringDirectory build/task17/a4 -AssetDirectory build/task17/assets-title-only `
  -IndentHwpx build/task17/indent-title-only.hwpx -PdfToText $pdfToText -PdfToPpm $pdfToPpm `
  -OutputDirectory build/task17/corpus-final
```

## 실환경 검수

한글 2024 상호 편집·재저장, 화면 읽기와 두벌식 IME, 실제 Agent 계정, 실물 인쇄, 오프라인 클린 설치는 보고서에서 각각 `NOT_RUN`이다. 최종 통합 빌드 검수도 `NOT_RUN`이며 감독자가 통합 리비전과 패키지 지문을 지정하면 해당 빌드에서 재실행한다. [실환경별 재착수 조건](nr-08-nr-26-authoring-pair.md#실환경-및-최종-통합-검수)
