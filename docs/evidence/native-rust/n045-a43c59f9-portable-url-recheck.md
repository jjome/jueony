# NR-25 / N045 a43c59f9 기관 서비스 URL 사전 검사 재검증

제품 a43c59f9de66905978dd4c00499b63926e5df096. 전용 작업트리 C:/Users/jjome/.codex/worktrees/c923/jueony, codex/jueony-parallel-16-packaging. Test-NativeEditorInstitutionKit.ps1은 고정 제품 기준과 동일했다. 기존 [포터블 allowlist 검수](n045-b52b40691-portable-localhost-preflight.md)의 스크립트에서 제품 경로와 두 신뢰 지문만 바꿨다.

a43c59f9 ZIP SHA-256 f95a849e1e0729c5c7c768d05665042fcf5223b38ada51e8ed00e6ae4e9bae63를 확인하고 새 폐기 경로에 풀었다. 19개 파일과 패키지 매니페스트 SHA-256 01ff774064cb4f7bc2d4e8b232c5d2ac7ddda08cee5b71ff03a98c0f0e0b710d를 확인했다. 키트에 합성 정책을 추가한 뒤 같은 https://localhost:9443/v1/responses를 서비스 URL로 선언하면 OfflineAssetsVerified가 반환됐다. 기관 자산 4개가 확인됐고 PopplerManifestSha256은 null이다.

선언의 포트만 9444로 바꾸고 변경 선언 자체의 SHA-256을 명시했다. 동일한 정책에 대해 Managed policy destination is not a declared service URL.로 거절됐다. 검사 전후 폐기 키트 파일 전량과 기존 ZIP·패키지 매니페스트·합성 PDF, 이전 정책과 선언 두 개의 SHA-256이 일치했다.

~~~powershell
& <새 폐기 루트의 check.ps1> -Artifact (Resolve-Path build/nr25/release-a43c59f9).Path
~~~

기존 저장소 루트의 build/nr25/n045-a43c59f9에 check.ps1과 실행 로그가 있다. check.log SHA-256 f585ff458fb6febd9f4553a720997b14405e2e32cee48387f3e9c0216433e70a, preserved.log SHA-256 e30b0b6adb744a2f0c12373d8f13927b2bdf7e2fd4010edd92b57844946a8184. 실행 종료 0이다.

이번 검수는 정확 URL 대조에 한정한다. 다른 로컬 자산 누락·변조, 실제 localhost 접속, 제품 런타임의 허용 및 차단, 운영 인증·설치·외부 연결·새 빌드는 미실행이다.
