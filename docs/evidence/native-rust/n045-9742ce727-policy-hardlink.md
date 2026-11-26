# NR-25 / N045 기관 정책 하드 링크 사전 검사

검사기 기준 9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523. 변경 전 scripts의 Git diff가 해당 기준에 대해 비어 있었다. 제품 실행 파일은 기존 8b7a978437b394edfd3fea2e1586a517da030b65 ZIP에서 재사용했고 실행하지 않았다. ZIP SHA-256은 2cc1fb7807b3b96e5879dc7bbb8efa6394003662e035750ab0bfaaad0197411f, 패키지 매니페스트는 16a2d5123e978f696d6ae81d4310dcec6eeb4a60df18aa3a7d4aa28e82b7cbc4다.

폐기 ZIP 사본의 institution/policy.json에 빈 규칙의 합성 정책을 넣고 바이트 SHA를 선언했다. 일반 파일은 통과했다. 파일을 키트 바깥의 같은 폐기 작업 디렉터리로 옮긴 뒤 같은 바이트의 NTFS 하드 링크를 원래 키트 경로에 만들었다. PowerShell LinkType은 HardLink, Attributes에는 ReparsePoint가 없었다. 변경 전에는 승인 선언과 바이트가 같으므로 OfflineAssetsVerified가 반환됐다. 변경 후 동일 사본은 Hard-linked managed policy로 거절됐다. 합성 외부 파일·정책·승인 선언·기본 ZIP의 SHA는 유지됐다.

패치는 관리 정책을 파싱해 절대 경로를 반환하기 직전에 해당 정책 파일만 하드 링크인지 확인한다. 현재 링크 상태에 대한 사전 검사다. 사전 검사 뒤 관리 경로가 교체되는 경우 또는 다른 자산의 하드 링크까지 검사하는 변경은 포함하지 않았다.

재현은 저장소 루트에서 합성 정책과 사용 가능한 NTFS 폐기 경로를 지정한다. 운영체제의 하드 링크 생성 권한이 필요하다.

~~~powershell
./scripts/test-native-editor-institution-policy-kit.ps1 -PackageDirectory build/nr25/release-8b7a9784/kit/package -ExpectedManifestSha256 16a2d5123e978f696d6ae81d4310dcec6eeb4a60df18aa3a7d4aa28e82b7cbc4 -PolicyFixture <regression-policy.json> -HardLinkProbe -ScratchDirectory <새 폐기 경로>
./scripts/test-native-editor-institution-kit.ps1 -ScratchDirectory <새 합성 회귀 경로>
~~~

기존 정책 회귀에 하드 링크 거절을 추가해 실행했다. 일반 키트, 하드 링크·해시·누락·주소 거절 및 별도 폐기 폴더 복사 후 고지 9개·패키지 인벤토리 대조가 통과했다. 합성 범용 사전 검사 회귀도 14건 통과했다. build/nr25/n045-9742ce727-hardlink의 baseline.log, fixed.log, policy-regression.log, synthetic.log에 있다. 실제 설치·외부 연결·서명·배포, 실제 Poppler 동봉, 새 링크는 없었다.
