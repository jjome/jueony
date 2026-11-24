# NR-26 정규 릴리스와 격리 키보드 검수

작업 17 · NR-08/NR-26 · Windows x64 GNU Rust 1.93.1

`Verify-NativeReleaseCheckpoint.ps1`은 지정한 전체 Git SHA의 아카이브를 별도 경로에 풀고 준비 엔진의 기준 커밋, 입력 ID와 각 패치 해시를 대조한다. 오프라인 Cargo 릴리스는 제품 라이브러리와 모든 바이너리를 기본 기능으로 빌드한다. 키보드는 같은 기준의 테스트용 소스 사본과 기존 검증 캐시로 따로 컴파일한 뒤, 비활성 Win32 데스크톱에서 쪽을 넘는 Shift+화살표 선택, Delete·Undo 및 HWP·HWPX 원본 바이트를 확인한다.

## 실행

```powershell
& ./scripts/Verify-NativeReleaseCheckpoint.ps1 -Commit $approvedCommitSha `
  -ToolsDirectory 'C:/Users/jjome/Documents/work/projects/jueony/jueony/.tools' `
  -OutputDirectory "build/task17/release-$($approvedCommitSha.Substring(0,8))"
```

`results.json`은 정규 비테스트 빌드와 키보드의 판정을 따로 기록한다. 레포지터리 아카이브, 컴파일러와 실행 파일 해시 및 단계별 로그를 같은 폴더에 둔다. `-PrepareOnly`는 아카이브와 엔진·검수용 소스 준비를 검증하고 두 실행을 `NOT_RUN`으로 기록한다. 정규 릴리스 빌드와 키보드 프로브는 감독자가 보낸 수정 이후 SHA에서 실행한다.

`db397fee202113860498708d3ae3843abc454549`에서 사전 준비가 통과했다. 엔진 입력 ID는 `1bf746d86ab660f6`이다. 영수증은 `build/task17/release-preflight-db397fee/results.json`에 있다.

한글 2024, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치·인쇄와 최종 출시는 환경 확인 대기로 `NOT_RUN`이다.
