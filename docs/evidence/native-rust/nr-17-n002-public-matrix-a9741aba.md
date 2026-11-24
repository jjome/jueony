# NR-17 N002 공개 코퍼스 Windows 회귀

기준 `a9741abaf109d03f29804e6949d8295a74478a87`. Windows GNU Rust 1.93.1에서 현재 래퍼와 일반 CLI를 기존 오프라인 의존성으로 빌드했다. 준비 엔진 `51a97fdb577378f1`의 베이스와 패치 254개의 이름·해시를 대조했다.

기존 프로젝트의 `.tools/public-documents`에 있던 공개 사본을 `build/tenth-public-corpus-complete-236/report.json`의 입력 SHA-256과 대조했다. MCST와 python-hwpx 0–3을 기존 공개 5문서로 실행했고 ACRC를 추가 대조했다. 입력은 격리 worktree로 복사해 사용했다.

| 입력 | HWP 출력 | HWPX 출력 |
| --- | --- | --- |
| MCST 입찰 HWP | 15쪽 재열기 | 15쪽 재열기 |
| python-hwpx-0 서식 | 1쪽 재열기 | 1쪽 재열기 |
| python-hwpx-1 메모 | `ContentLoss`, 파일 없음 | 1쪽 재열기 |
| python-hwpx-2 수식 | 1쪽 재열기 | 1쪽 재열기 |
| python-hwpx-3 양식 | `ContentLoss`, 파일 없음 | 3쪽 재열기 |
| ACRC 채용 HWPX, 추가 대조 | 41쪽 재열기 | 41쪽 재열기 |

기존 10개 출력 경로 중 8개 성공, 2개 의도된 차단이다. 모든 경로의 기존 대상 충돌은 `TargetExists`였고 기존 대상과 원본·격리 입력 사본의 바이트를 보존했다. 실제 CLI `convert`와 `inspect`를 사용했다.

`native_public_conversion` 3건도 통과했다. 고정 공개 편집본 MCST·python-hwpx-0의 승인 변환은 도메인과 CLI의 출력 바이트 및 입력·출력 쪽 지문으로 대조했다. python-hwpx-1의 메모와 python-hwpx-3의 누름틀은 손실로 차단했으며 같은 형식 사본을 재열었다. 합성 회귀는 common 표 배치, 영어 줄 나눔 세 단위, 잠금, 표 셀 메모 소유·내용을 검사했다. 표현할 수 없는 별도 메모 Author는 출력 생성 전에 차단됐다.

```powershell
$o = 'build/rhwp-wrap/nr17-n002-a974'
& "$o/matrix.ps1"
$env:JUEONY_N002_CORPUS = '<original-local-project>/build/tenth-public-corpus-complete-236'
& "$o/native-public.exe" --include-ignored --test-threads=1 --nocapture
git diff --check
```

기존 통합 시험은 `cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_public_conversion -- --include-ignored --test-threads=1 --nocapture`로도 재현할 수 있다. 매트릭스는 빈 출력 경로에서 실행한다.

| 로그 | SHA-256 |
| --- | --- |
| `matrix.log` | `e9fc7778f7e2f524b83ba68f5c59f7b99c992be8d342b63a1d26ad37810528b9` |
| `field.log` | `eff95b3d47c3a613d71b23310419fbee6bf511585c1a95d0c8859ed157069393` |
| `engine.log` | `6c1a37506487e4910e6ab9e1d0dd7b250843ce88cbf0969b739cfe94a319cca2` |

공개 원본 매트릭스는 형식과 재열기·쪽 수를 검사하고, 네 의미 속성의 직접 대조는 합성 시험과 지정 공개 편집본에 한정된다. 전체 원본의 페이지 픽셀 동일성, 독립 한글 및 다른 외부 앱은 실행하지 않았다. 로그에 기존 표 overflow 및 overlap 진단이 있다. 공개 바이너리와 제품 코드는 커밋에 포함하지 않았다.
