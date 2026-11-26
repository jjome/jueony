# NR-25 b52b40691 로컬 선택 Poppler 검수

기존 b52b406910730a201696f0e929219dbcd369de65 앱 payload와 신뢰 매니페스트 10456db96df272a4a13975b0f20677e53a5c60bb875c5720073e7cfc7a8696b4를 그대로 사용했다. 실행은 전용 worktree의 build/nr25/poppler-closure-b52b40691에 한정했다.

[프로젝트 Poppler 원본 기록](nr-07-cli-pdf-poppler.md)의 로컬 .conda 파일 SHA-256 3fdbb4caf50ecae4fa447cb7a7d6d5b521a39ae8d4de4f6565e0ce9cd6d7f903를 확인했다. tar로 같은 아카이브에서 pdftotext.exe, poppler.dll, info/licenses/COPYING을 읽었다. 실행 파일 SHA-256은 기록과 같은 1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f다. 아카이브 DLL은 14aea32cf3c858de57a22a59ff315615f0f28d253675a24e26364b0431bd84e5이며 번들 DLL ee273f08de839835ea777f512b4b534e5b1f4c52ec1307810fdfffe237d618b1과 달라 아카이브의 같은 빌드 쌍을 사용했다.

llvm-objdump -p로 이 쌍의 DLL Name 항목을 재귀 확인했다. CodexPrimaryRuntime의 dependencies/native/poppler/Library/bin에서 나머지를 조달했고, API set과 System32에서 해결되는 항목을 제외했다. 실행 파일 포함 PE 22개의 출처와 SHA는 qa-closure.log에 있다. 원본 COPYING은 POPPLER-COPYING.txt로 그대로 보존했다. THIRD_PARTY_NOTICES.txt에는 검수 전용 원본 위치와 범위를 기록했다. 다른 DLL의 배포 고지는 확보하지 않았으므로 이 조합은 로컬 QA 전용이다.

| 파일 | SHA-256 |
| --- | --- |
| poppler-qa/poppler.json | cdde3de8e9c5defacb8c1e79e5131a34e52f7b809df8ff4864694d4be2ccc86a |
| POPPLER-COPYING.txt | ab15fd526bd8dd18a9e77ebc139656bf4d33e97fc7238cd11bf60e2b9b8666c6 |
| THIRD_PARTY_NOTICES.txt | b91e51f822eb143515c52408dfb5df026e5884efc8674cf0300d32ad8eea01b5 |
| Jueony-b52b40691-poppler-local-QA.zip | ccb5f7869917d1556dc412fe54b50c974d75f541bb6880b44d8eadb33a7a6890 |
| copy.hwpx | d4f296f77e18abdbc9fd6c695172263cd9d6f9bd358d251c017d617461b2fd03 |

1. New-NativeEditorOfflineKit.ps1에 기존 release-b52b40691/kit/package와 앱 SHA, poppler-qa 및 위 Poppler SHA를 명시해 새 kit에 생성했다. 로컬 ZIP을 풀고 두 디렉터리의 전량 SHA를 대조했다.
2. 풀어낸 키트의 Package-NativeEditor.ps1 -VerifyDirectory와 Test-NativeEditorPoppler.ps1 -Directory extracted/poppler -ExpectedManifestSha256 <위 SHA> -PdfFixture <기존 release-b52b40691/sample.pdf>가 통과했다. Poppler 진단은 시스템 PATH만으로 ExtractionPassed를 반환했다.
3. 시스템 PATH와 프로세스 전용 JUEONY_PDFTOTEXT=<extracted/poppler/pdftotext.exe>에서 해당 키트의 jueony-doc.exe로 review-pdf, import-pdf --accept-text-loss, inspect copy.hwpx 1을 차례대로 실행했다. 계획 d462688c9f5119b407f90a887979c6a32ed7d0d13b3a89a44eb3e07e1afae482로 1쪽 HWPX 및 표 0개를 확인했다.
4. 잘못된 신뢰 SHA와 별도 복제본에서 매니페스트에 공백을 추가한 경우는 모두 Poppler manifest SHA-256 mismatch.로 거절됐다. 변조 조합의 출력 키트는 생성되지 않았다. 기본 키트 파일 전량, 기존 기본 ZIP, 합성 PDF 및 풀어낸 검수 키트의 바이트를 전후 대조했다.

설치, 제품 변경, 배포 자격 판정, 외부 네트워크, 다운로드, Rust 링크, 키트 공유는 없었다.
