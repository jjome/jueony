# N045 / NR-25 휴대용 ZIP의 localhost 기관 정책 사전 검사

제품 기준 b52b406910730a201696f0e929219dbcd369de65. 전용 작업트리의 기존 [검수 키트](nr-25-b52b40691-windows-kit.md)를 사용했다. ZIP SHA-256 3e00c86e53a83b8973fdbc415a8b5cd88b96b0bbf5d067840c44897c5f83a925를 검사한 뒤 새 폐기 경로에 19개 파일을 풀었다. 패키지 매니페스트 SHA-256은 10456db96df272a4a13975b0f20677e53a5c60bb875c5720073e7cfc7a8696b4다.

키트 사본에만 합성 institution/policy.json을 추가했다. 패키지 매니페스트, 두 공지, 루트 스크립트 3개, 선택 정책과 앱·정책 경로를 선언했다.

- Package-NativeEditor.ps1 -VerifyDirectory 및 Test-NativeEditorInstitutionKit.ps1을 로컬 파일에 실행했다. HTTPS 목적지 https://localhost:9443/v1/responses와 같은 서비스 URL의 선언은 OfflineAssetsVerified를 반환했다. 기관 자산 4개를 확인했고 절대 경로는 폐기 키트의 정책 파일을 가리켰다.
- 정책 바이트를 유지하고 외부 선언의 포트만 9444로 바꿨다. 변경 선언의 자체 SHA-256을 정확히 전달해 선언 파일 변조와 목적지 미일치를 구분했다. 검사기는 Managed policy destination is not a declared service URL.로 거절했다. 두 검사 전후 정책 포함 파일 전량과 패키지 매니페스트를 해시 대조했다.

| 파일 | SHA-256 |
| --- | --- |
| approved.json | 925b0502456a8b680f91526e1b15762ef0560a415202bbef0ce6c65fdde8180a |
| different-port.json | ed17dd27e9ceeef0563d371c9c8f2f8b0f3ff2f260f58cfe32e0d4ec4b4f5e1a |
| institution/policy.json | 645068c28e41abe8dd597b716f927ed7275104e8c146eac5cfa3bda38ac9caee |

저장소 루트에서 `pwsh -NoProfile -File build/nr25/n045-b52b40691-d21ffd9b/check.ps1 -Artifact <release-b52b40691 절대 경로>`를 새 폐기 디렉터리에 복사한 스크립트로 실행한다. 같은 경로의 check.log에 검수 결과가 있다.

서비스 주소는 정적 대조에만 사용했고 서버 시작·접속, GUI·CLI 실행, 설치, 새 링크는 없었다. Poppler 폴더와 역할이 없으며 결과의 PopplerManifestSha256은 null이었다. 실제 폐쇄망·기관 인증, 제품 런타임 허용/차단, OS 정책·사용자 설정 및 Poppler 동봉 키트는 검수 범위 밖이다.
