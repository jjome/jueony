# NR-17/26 정규 설치 CLI의 DOCX 단일 표 비교

main 점검 기준 `d2f5fcc06fff89de7f1f51759307f497cbdac312`. 기존 폐기 설치 디렉터리 두 개를 각 키트의 `Package-NativeEditor.ps1 -VerifyDirectory -ExpectedManifestSha256`으로 검증했다.

| 제품 | 패키지 매니페스트 SHA-256 | 설치 CLI SHA-256 |
| --- | --- | --- |
| `26b3b61dbb26ee0fde3a89dba96e94f925d26e06` | `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00` | `f0a2df7d1b5f902cd3154684385a0fca2a70e1d7d8fdfadd5b8e4f3df255307b` |
| `712b82875b039322459a7eabfe493806d9dd3b45` | `307e7f190e5b3961705bb2e17c8c0ba0bae457381ca097ed4f3ae7b6aa630918` | `5020181cedb2356972180252eae1a15badc6a30e2dfe0940be95460d99face4e` |

같은 합성 DOCX 두 개를 두 설치 CLI에 입력했다. 일반 시료는 본문에 단일 2×2 표를 두고 셀을 행 순서대로 `가😀`, 빈 문자열, `third`, `fourth`로 채웠다. 병합 시료는 첫 행에 `gridSpan=2`를 사용했다. SHA-256은 일반 `2de2add49fc510c499e410559f30cb317dc4b5cf4fb835a923651e03bceb126f`, 병합 `0363ea7d66f20ef288f930aa6c568f4268b7dab6115e0f244b347ac70f42c909`다.

- 일반 시료는 712b8287의 검토에서 행·열·셀 텍스트 보존과 스타일·크기 손실을 고지했다. 승인 후 재열기에서 HWPX 한 쪽·표 하나·셀 네 개를 확인했고 섹션 XML에서 좌표와 네 값이 일치했다. 26b3b61d는 같은 입력의 평탄화를 고지했고 재열기에서 표 0개와 문단 순서 `가😀|third|fourth`를 확인했다.
- 병합 시료는 양 제품에서 평탄화를 고지했다. 두 제품 모두 표 0개와 동일한 본문 순서를 재열었으며 출력 해시도 같았다.
- 네 조합 모두 `review-docx`가 실제 원본 SHA를 반환했다. `import-docx --accept-text-loss <source> <new-target.hwpx> <SHA-256>`에서 틀린 SHA는 출력 없이 거절됐고 올바른 SHA는 저장됐다. `inspect <target> 1`로 별도 재열었다. 같은 경로로 재요청하면 `TargetExists`로 거절됐으며 원본과 기존 출력 해시가 유지됐다.

로그·시료·출력은 `build/task17/712b8287/docx-compare/`에 있다. `final.log` SHA-256 `b003ed9596c0a2a9b9c811c477fb3990ff0481f9f94729f35dc028d3d57cd848`. 초기 검수는 PowerShell의 배열 패턴 판정을 문자열 판정으로 수정했다. 앞뒤 문단이 있는 후속 구현, 실제 Word, 사용자 설정, 외부 요청, 새 빌드 및 공용 main 변경은 실행하지 않았다.
