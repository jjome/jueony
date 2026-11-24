# NR-25/26 N045 정규 설치본의 손상 정책 실행 거절

작업 17 · 2026-11-25 · Windows x64

고정 제품은 `9cfcb7a27865c0f25809861bf65ba50786529190`, 준비 엔진은 255패치 `14adbbf83c779371`이다. 기존 오프라인 키트의 패키지 매니페스트 `b17a0a9aa26748b374ff8bfd1807580b8f7438519a8ae2dc6d348fe03b812d71`, 엔진 매니페스트와 실행 파일 3종을 확인했고 설치 실행 파일도 같은 지문이었다. 사용한 설치 GUI SHA-256은 `ba673ef96cbafcfd4847187e7a62ac2bc58ce1e4edc7d6f0b2c302ddeaa8b304`다. [설치 지문 전체](nr-25-9cfcb7a-installed-round.md)

기존 N045 키트 검수는 설치 전에 자산 해시 변조, 필수 자산 누락, 미선언 주소를 거절하는 경우를 다뤘다. 이번에는 **설치가 끝난 정규 GUI에서 구문이 손상된 정책 JSON을 실행 중 읽었을 때의 거절** 한 가지를 확인했다.

폐기 Known Folder에 합성 업무와 대화 모델만 구성했다. 스크래치의 손상된 JSON 절대 경로를 검사 프로세스 환경 변수 `JUEONY_INSTITUTION_POLICY`로 전달하고 종료 뒤 제거했다. GUI 메뉴 `1702`에서 합성 선택 본문, 모델, 새 합성 키를 입력했다. 외부 동의 화면에서 검토를 승인하자 주 창 하단에 **기관 전송 정책 구성이 올바르지 않습니다.**가 표시됐다. 키 저장 창과 응답 창은 나타나지 않았으며 자격증명 디렉터리가 생성되지 않았다. 문서·업무·손상 JSON 지문을 보존했고 검수와 편집기 모두 정상 종료 코드 `0`이었다.

고정 소스 `window.rs`에서 정책 파싱 오류는 자격증명 저장 확인과 제공자 작업 생성 전에 반환된다. 폐기 프로필에는 저장 키가 없었고 새 키의 저장 여부를 묻는 창은 응답하지 않도록 검수기를 구성했다. 따라서 차단이 예상과 다르게 작동해도 이 고정 릴리스에서 검수기가 제공자 작업으로 진행할 수 없다. 운영 연결과 패킷 캡처, 다른 N045 정책 경우, OS·장치 정책 변경 및 새 빌드는 수행하지 않았다.

```powershell
$run = 'build/task17/9cfcb7a'
$receipt = Get-Content "$run/installed.json" -Raw | ConvertFrom-Json
& ./scripts/Verify-NativeInstalledPreviews.ps1 -Probe MalformedPolicy `
  -SourceRoot "$run/source" -InstallDirectory $receipt.install `
  -EditorSha256 $receipt.sha256.'jueony-editor-native.exe' -ScratchDirectory $scratch
```

별도의 빈 폐기 Known Folder와 새 `$scratch`를 사용한다. 실행 로그 `build/task17/9cfcb7a/n045-malformed-runtime.log` SHA-256은 `ad2de54dd8526a124d14686823291a02ced79c4c4408a1db6aad408f936b3821`이다. 시각 확인에 사용한 `n045-malformed-runtime/malformed-policy-notice.png` SHA-256은 `530ab73346fa0912a41d6842b44189170af46915d0af8517b969a120bc8be0eb`이다.
