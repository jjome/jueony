# NR-26 19d99f26 최종 제품 기준 독립 Windows 검수

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

고정 제품 기준은 `19d99f26a5498d9c74a5a5b30e03a3af06d3f37b`다. 아카이브 SHA-256은 `8f33f6625ba74faf39aff4847408c994bf120efb2d9cdf0d2adbcc0ca3d70007`이다. 기존 준비 엔진의 253개 패치를 모두 대조한 뒤 사본에 새 `native-preview-cached-page-tree.patch`만 적용하고 역적용 점검을 했다. 새 준비 ID는 `51a97fdb577378f1`, 패치 SHA-256은 `b8179d28ac9ec4688e4a3b72b0d9a7274f02ec2e77689d21d9342a9d11294c20`이다.

## 실행 범위

독립 아카이브의 `apps/editor-native/Cargo.toml`과 독립 출력·프로필을 사용했다. 이전 `1e233aa2`의 의존성 캐시를 복사했고, 새 엔진·래퍼·편집기를 다시 컴파일했다. 빌드와 기본 테스트는 기본 제품 기능으로 실행했다.

## 정규 Windows 릴리스

독립 비테스트 빌드는 종료 코드 0이었다. 편집기·문서 CLI·업무 실행 파일 3개를 생성했고 편집기 경고 18개가 보고됐다. `build/task17/release-19d99f26/release-results.json`에 실행 파일의 해시가 있다. 결과 파일의 SHA-256은 `31784fcb36958f841d2a401957915767daff8e7611a5d7171c5bd9e8e4ceb580`, 빌드 로그 SHA-256은 `caf90990607569a2170834522323012758574eb7105692154e1e6f3a876e2f21`이다.

## 명령

```powershell
$root = 'build/task17/release-19d99f26'
$common = '--release','--locked','--offline','--target','x86_64-pc-windows-gnu',
  '--jobs','2','--manifest-path',"$root/source/apps/editor-native/Cargo.toml",
  '--target-dir',"$root/cargo-target"
& $fixedCargo build @common --lib --bins
& $fixedCargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

## 독립 기본 제품 회귀

Cargo의 직접 종료 코드는 0이었다. 47개 타깃에서 타깃별 마지막 요약을 집계해 367건 통과, 0건 실패, 26건 기본 제외를 확인했다. 하위 프로세스 요약 두 줄은 집계에서 제외했다. 기본 제외의 구성은 라이브러리 5건, CLI 1건, 편집기 18건, PDF 통합 2건이다. 기존의 데스크톱·Poppler·정션/링크 권한·전용 자식 진입 조건을 유지했다. 기능 플래그가 필요한 테스트는 별도 범위다.

이번 독립 실행에서 실제 WinRT PDF 래스터 단언과 편집기 프로세스 종료가 통과했다. 제품 바이너리 3개의 해시는 테스트 후에도 릴리스 직후와 같았다. `build/task17/release-19d99f26/final-results.json`의 SHA-256은 `20efed2305e6a57d61730b437165161a3a6b77bece28a3799a74e482aa2bf548`, `default-cargo-tests.log`의 SHA-256은 `9edd2c06443127f12cac1c87b565b3dff002ebc982f063300986cc3876dd9545`다.

## WinRT 첫 실행과 제품 비교

감독 기록의 첫 통합 실행은 WinRT PDF 래스터에서 `0xc0000005`를 보고했다. 같은 기준의 해당 검사 단독, 편집기 타깃, 전체 Cargo 재실행에서 재현되지 않았고 원인은 미확정이다. 이는 앞선 `ffd607f4`에서 자식 분리로 해결한 테스트 종료 오류와 별도 기록이다. [통합 성능·WinRT 보고서](../../native-rust-progress.md#nr-09)

제품 변경은 같은 리비전·표시 쪽의 본문 편집에서 조판 트리를 재사용한다. 작업 12의 제품 비교에서 양형식의 화면 픽셀·캐럿과 같은 쪽 및 새 쪽의 무효화 동작이 일치했다. 이전 격리 후보의 12쌍에서 편집→프레임 중앙값이 23.5~54.0% 줄었다고 보고됐다. 작업 17은 이 수치를 다시 계측하지 않았다. 한글 2024·레거시와 같은 환경의 제품 성능 비교, 실제 IME는 미확인이다. [비교 범위와 검증 이력](../../native-rust-progress.md#nr-09)

## 최종 출시 및 전체 기능

**보류.** 통합 인계 기준 26개 NR은 완료 4개, 부분 22개다. 이관표 실행 행 246개 중 구현 완료 11개, 부분 65개, 계획 170개이며, 검증 완료 9개, 부분 66개, 미실행 171개다. 범위·표 셀 메모와 복합 필드, 교차 형식 스타일 리소스 이식, Session/UI 컨트롤러 분리, 기관 오프라인 배포 정책이 후속 범위에 남는다. [전체 기능 인계와 집계 기준](nr-16-task-01-ffd607f4-handoff.md)

한글 2024 활성화와 동일 글꼴, 사용자 소유 테스트 세션의 실제 두벌식·클립보드·화면 읽기와 모니터/DPI, 물리 프린터·드라이버·용지, 승인된 공급자 시험 계정·모델·기관 망과 별도 Windows 계정·ACL·공유 경로·MCP, 오프라인 클린 Windows 및 서명된 최종 배포본이 필요하다. 실제 기기와 계정은 설정하지 않았으며 위 실환경 항목은 모두 `NOT_RUN`이다. [재착수 조건과 확인 절차](nr-26-69bee461-memo-view-release.md#최종-출시-판정)
