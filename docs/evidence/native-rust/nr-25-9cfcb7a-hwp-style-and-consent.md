# NR-25/26 9cfcb7a HWP 기관 스타일과 전송 동의

작업 17 · 2026-11-25 · Windows x64

공식 설치 제품 `9cfcb7a27865c0f25809861bf65ba50786529190`과 준비 엔진 `14adbbf83c779371`(255패치)을 재사용했다. 기존 패키지 매니페스트 SHA-256은 `b17a0a9aa26748b374ff8bfd1807580b8f7438519a8ae2dc6d348fe03b812d71`이다. 실행에서 확인한 설치 GUI SHA-256은 `ba673ef96cbafcfd4847187e7a62ac2bc58ce1e4edc7d6f0b2c302ddeaa8b304`, 문서 CLI와 업무 CLI는 각각 `b2c4f75eac5de82a0de927b7cf72e6649e4b27c0cbea1511cfbf53a520141a48`, `a3c2025ed4d1354dcad269b63bd4c1d9036a7565d7e6a4a04dc814e17c42016c`다. 각 기능에 별도의 빈 폐기 Known Folder를 사용했다. [기존 설치 근거](nr-25-9cfcb7a-installed-round.md)

- **N013 `1701` PASS.** 정규 HWP 창에서 선택 문단에 직접 오른쪽 정렬을 적용한 뒤 `direct-format.hwp`를 저장했다. 읽기 전용 구조 대조에서 문단의 직접 정렬은 `right`, 저장 스타일 ID `0`의 정렬은 `justify`였고 본문은 그대로였다. 사본을 정규 GUI에서 다시 열고 합성 JSON 선택을 한 차례 취소한 뒤 미리보기를 열었다. GUI는 저장 스타일 `justify`를 표시했고 같은 이름의 프로필과 37pt 크기 차이를 표시했다. 직접 정렬 때문에 프로필 정렬 차이가 표시되지 않았다. 컨트롤 `610`은 읽기 전용이고 적용 버튼은 없었다. 업무 CLI의 업무 ID, 슬롯 2, 파일·정의 지문을 GUI와 대조했다. 문서·원본·업무·JSON 해시를 유지했고 새 번호 배정 파일이 생성되지 않았다.
- **G086 `1702` PASS.** 같은 합성 HWP의 선택 본문으로 `gpt-4.1-mini`와 합성 키를 입력했다. 정규 GUI의 외부 전송 동의 창에서 대상 주소와 선택 문자열을 확인하고 취소했다. 응답 창과 자격증명 디렉터리는 생성되지 않았다. 고정 소스의 `confirm_model_request`는 이 취소에서 `None`을 반환하여 제공자 작업 생성 이전에 끝난다. 외부 전송을 승인하거나 운영 요청을 실행하지 않았다. 별도 패킷 캡처는 수행하지 않았다. 문서·원본·업무 해시를 유지했다.

두 실행과 모든 생성 편집기 프로세스는 정상 종료 코드 `0`을 확인했다. 두 검수 입력 HWP SHA-256은 `b749862bbb2f58f307e23126cc7fdeed838342c316e0731d4afc7f1aadaf4d5d`, 직접 서식 사본은 `02da742b7e7c2e1c5949c369714ced5512c84a6cb345440eb963cd3cb20fb02d`다. 정규 GUI에서는 HWP만 사용했다. 기존 HWPX 케이스는 재실행하지 않았고 N013에서 설치 CLI로 구조 대조용 HWPX 사본만 만들었다. 실제 계정·기관망, 물리 입력·IME와 한글 2024는 `NOT_RUN`이다.

## 재실행

```powershell
$run = 'build/task17/9cfcb7a'
$install = Get-Content "$run/installed.json" -Raw | ConvertFrom-Json
& ./scripts/Verify-NativeInstalledPreviews.ps1 -Probe $probe -Hwp `
  -SourceRoot "$run/source" -InstallDirectory $install.install `
  -EditorSha256 $install.sha256.'jueony-editor-native.exe' `
  -WorkspaceCliSha256 $install.sha256.'jueony-workspace.exe' `
  -DocumentCliSha256 $install.sha256.'jueony-doc.exe' -ScratchDirectory $scratch
```

각 폐기 프로필에서 `Gallery`, `Candidate`를 따로 실행한다. `build/task17/9cfcb7a/n013-hwp.log` SHA-256은 `63cd09df8ef243408b767cd3b5e5483feda0db5ca5519dab8f534ee8f49bbd1f`, `g086-hwp.log`는 `3863f3d414215f379a181bae8530d646f18c3c51bb527c0d690f7d7a53657be6`이다.
