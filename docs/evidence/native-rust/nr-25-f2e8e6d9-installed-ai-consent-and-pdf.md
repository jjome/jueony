# NR-25/26 f2e8e6d9 정규 설치 AI 동의와 디지털 PDF 사본

2026-11-25 Windows 검수. 제품 `f2e8e6d9dbdd81259ceb7ce333f8d41419aa8f0a`, 엔진 `2d33cc40da36477e` 256패치. 작업 01의 `build/rhwp-wrap/package-f2e8e6d9/offline-kit`에서 정규 `Install-NativeEditorPortable.ps1`을 실행하고 `Package-NativeEditor.ps1 -VerifyDirectory`로 게시본을 다시 검증했다. 설치 위치는 작업 17의 `build/task17/f2e8e6d9/install-17/Jueony-0.1.0-win-x64`다.

| 키트와 게시본에서 일치한 파일 | SHA-256 |
| --- | --- |
| `package.json` | `6d5f9cea3cff8120dae95cbc34dc9e58fcb9b2b5a9703b8b301c6263665af8b8` |
| `engine-source.json` | `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539` |
| `jueony-editor-native.exe` | `62b97158c3e427ee0abf5b8686f1fc935f435635ba31b7b6e000e6dbc9a3c1cd` |
| `jueony-doc.exe` | `6e39f242c47529f5a3ff958d9dfedadb4fb14f1f3f8d593fd2f373f60b7af703` |
| `jueony-workspace.exe` | `7037affeb7500b3a4d4190ba3d4ebcab64ff70a7601576c3e78cd37dc4882cf0` |

## AI 정규 메뉴

각 실행에 새 폐기용 Known Folder와 OpenAI `gpt-4.1-mini`가 지정된 합성 채팅을 사용했다. 실제 창 메뉴의 표시 문자열과 ID를 대조했다. N032는 로컬 문서 읽기 승인을, A010은 합성 새 스타일 이름 입력을, A011은 지원 수준 1 입력을 거쳤다. 합성 키로 외부 동의 창을 띄우고 목적지와 절대 경로가 포함되지 않은 고지문을 확인한 뒤 취소했다. 응답·키 저장 창이 나타나지 않았고 원본·작업 사본·합성 업무 상태의 파일 해시가 보존됐다. 통과한 편집기들은 정상 종료 코드 0으로 닫혔다.

| 메뉴 | HWP / HWPX | 두 로그의 SHA-256 |
| --- | --- | --- |
| N032 `1654` | 통과 / 통과 | `n032-{hwp,hwpx}-final.log` · `012172462ef593236828b1e74559ed5497a28a7b6ea7fafcffd5765516b91375` |
| A010 `1655` | 통과 / 통과 | `a010-{hwp,hwpx}-final.log` · `cb324b9c9f26fd254d539f85dca27477058f813aaf521dfdc3c22253d66918d0` |
| A005 `1656` | 메뉴 확인, 동의 도달 실패 / 동일 | `a005-{hwp,hwpx}-spaced.log` · `27fd6f8a88e73d3f61f906cb0a82c8b6e65b242c6103b669edbc309035ab3527` |
| A011 `1657` | 통과 / 통과 | `a011-{hwp,hwpx}-final.log` · `0b09191622394d038dec72765a25dde6fc23a2081126276a6c85f5758d59e2d4` |

재현은 `Verify-NativeInstalledPreviews.ps1 -Probe Candidate -ConsentMenu <ID> -ConsentDocument <합성 문서> -SourceRoot <고정 소스> -InstallDirectory <게시 위치> -EditorSha256 <위 GUI 지문> -ScratchDirectory <새 위치>`를 각 폐기 프로필에서 실행한다. HWP는 `-Hwp`, 본문 검사는 `-ConsentSelection`을 사용한다. 기존 합성 HWP는 `build/task17/5fc25ea0/g086-hwp/verified.hwp`의 `총사업비`, HWPX는 `build/task17/5fc25ea0/style-synthetic.hwpx`의 `앞쪽 합성`을 사용했다.

A005는 기존 합성 2×2 표를 복사하고 HWPX XML의 셀 높이를 282에서 5,000, 표 높이를 564에서 10,000 HWPUNIT으로 늘렸다. 설치 CLI로 HWP도 생성했다. 두 형식에서 `-ConsentCellPoint 145,169 -ConsentRectangleEndPoint 418,235`로 시작점과 끝점을 찍었다. 시작 지정 메뉴와 일반 셀 병합 메뉴의 활성 상태 및 AI 사각 셀 병합의 메뉴 ID는 확인했다. 두 형식 모두 상태줄에 “검토할 때 읽은 본문과 현재 본문이 다릅니다.”가 표시됐고 `OpenAI 요청` 창은 열리지 않았다. 이 경로에서 1656의 동의 취소는 미확인이다. 선택이 실제로 어느 셀 주소로 해석됐는지는 관찰하지 못해 제품 결함으로 단정할 수 없다. 실패 시 검수 소유 프로세스만 정리했고, 두 합성 파일과 작업 사본의 SHA-256 일치를 별도로 확인했다. 화면 근거는 각 `a005-{hwp,hwpx}-spaced/local-proposal-status.png`다.

## 디지털 PDF → 별도 HWPX

기존 합성 두 쪽 PDF `check-_p43063o/hwpx-1-2.pdf`와 같은 도구 디렉터리의 `poppler/Library/bin/pdftotext.exe`를 사용했다. `JUEONY_PDFTOTEXT`는 기존 승인 도구의 절대 경로이고 파일 SHA-256은 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`다. [기존 도구와 합성 문단](nr-07-cli-pdf-poppler.md)

```powershell
$review = & $installedCli review-pdf $sourcePdf | ConvertFrom-Json
& $installedCli import-pdf --accept-text-loss $sourcePdf $newHwpx $review.plan_sha256
& $installedCli inspect $newHwpx
& $installedCli import-pdf --accept-text-loss $sourcePdf $newHwpx $review.plan_sha256
```

텍스트 전용 손실 고지를 확인했다. 새 HWPX를 정규 CLI에서 2쪽으로 다시 열었고 본문 XML의 한글·영문 네 문단이 원래 쪽 순서와 일치했다. 같은 대상으로 다시 실행하자 `TargetExists`로 거절됐다. PDF 원본 SHA-256 `bc4818624c12f1a6bfdea877dae9a22b83d000fd0601fbb5c603ac02b5be97f0`과 HWPX 사본 SHA-256 `2f5c537857f7096491e90dedbd30429a9aaa9e849be544933144ab74cc068522`는 유지됐다. 로컬 `digital-copy-final.log` SHA-256 `5012de3ecf4abcb1bc773efa5fb6dbf37184fb19e38af2ddee7d878194bbb8d7`, `digital-copy-text.log`는 `d740760bd05c8b4681a6d535f121d252bde4b2ba7c92fb32a8524f022df8be47`이다. 로그는 모두 `build/task17/f2e8e6d9/` 아래에 있다.

PDF는 설치 CLI만 실행했다. GUI PDF 가져오기, v2 매크로 교환, 실제 AI 공급자·전송·응답·편집 적용은 미실행이다. A025 일반 메뉴, 스캔 OCR, N035 자동 갱신은 이 고정 키트의 범위에 포함하지 않았다. 새 빌드, 실제 사용자 자료·프로필, 공용 main·진행 문서·원격 변경은 없었다.
