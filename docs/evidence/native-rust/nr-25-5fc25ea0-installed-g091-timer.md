# NR-25/26 5fc25ea0 정규 설치 G091 자동복구 타이머

작업 17 · 2026-11-25 · Windows x64

기존 제품 `5fc25ea0a6cd18f0a3526c350234d4faf8925bfa`, 255패치 준비 엔진 `14adbbf83c779371`의 정규 설치본을 사용했다. 키트 매니페스트 `e2610074d626e12f890e0e073ff9eebcfe595c490451222f787cd571d78ba5c4`와 설치 파일 3종을 재확인했다. GUI SHA-256은 `c0feefc04080dcc83dbe9e28630bc591499348bc22e9853eb5c8af8c2b670324`다. [설치와 전체 지문](nr-25-5fc25ea0-installed-proposal-consent.md)

합성 업무가 활성화된 별도 폐기 Known Folder에서, 보관된 `object-stories.hwpx`를 바탕으로 첫째·셋째 쪽에 직접 글상자가 있는 문서를 준비했다. HWP 입력은 동일한 설치 CLI로 변환했다. 설치 CLI가 두 입력의 형식과 3쪽을 확인했다. 정규 메뉴로 셋째 쪽으로 이동해 글상자 편집 창에 `새😀글`과 UTF-16 선택 `0..3`을 설정하고 확인했다. 저장 명령이나 합성 복구 레코드 주입 없이 제품의 1초 타이머와 3초 유휴 조건을 기다렸다.

HWPX 최종 실행에서는 24초 동안 `.snapshot`과 `.selection-v4`가 생성되지 않았다. 정규 창의 셋째 쪽에 편집된 글상자가 남아 있었고 상태줄에 **자동 복구본을 저장하지 못했습니다.**가 표시됐다. 검수기에서 생성한 작성 PID `12792`만 종료하고 다른 PID `14920`에서 정규 실행 파일을 다시 열었다. 복구 제안이 없었고 새 프로세스는 정상 종료했다. 입력 HWPX SHA-256 `f3389f20c25191ea9f4f9ed3a855c5b6574bb08752de01f0b4791ee883730864`, 보관된 합성 원본과 업무 파일 지문은 유지됐다.

HWP에서도 같은 게시 실패와 별도 프로세스의 복구 제안 부재를 확인했다. 초기에는 글상자와 일반 본문을 같은 문단에 둔 합성 HWP에서 개체 편집이 거절됐다. 셋째 쪽에서 글상자를 독립 문단에 놓고 일반 본문을 다음 문단으로 분리한 뒤, 두 편집이 화면에 나타났다. 작성 PID `12688`을 강제 종료했고 읽기 PID `15000`은 정상 종료했다. 시험 입력 HWP SHA-256은 `7eddd0b464e024dd635653927eda48b8e86721eaced485968e8439cb590cc928`이었다. 로그 `g091-hwp-adjusted.log` SHA-256은 `1b5a32dc394b0b43c2f75095ee10897efc06ab6d579f44aaa79137e82d896324`, 실패 메시지 스크린샷은 `fea013d1916197b55ccd40fe7162e4571514740d9bc00eeed2d1a05c7193bfbe`다.

동일한 폐기 업무 복구 폴더에서 합성 파일만 사용한 같은 디렉터리 `MoveFileExW(..., 0)` 대조는 **Win32 5**였고 새 대상이 생성되지 않았다. 작업트리의 같은 대조는 **Win32 0**이며 대상 바이트가 같았다. 이 오류 번호는 독립 대조에서 관찰한 값이다. 제품 내부 실패의 OS 오류 코드는 계측하지 않았다.

새 폐기 프로필에서 HWP를 한 번 더 실행하면서 읽기 전용 ACL·파일시스템 정보를 채집했다. 두 위치 모두 NTFS 일반 디렉터리였고, 폐기 복구 폴더의 상속 허용 ACE는 5개, 작업트리 대조군은 4개였다. 양쪽에서 임시 파일 생성과 배타적 읽기·쓰기 열기 및 닫기가 성공했고 GUID 대상은 미존재였다. 이 조건에서도 폐기 Known Folder만 `MoveFileExW` 오류 5였다. 대조 파일의 기존 이름 충돌이나 배타적 열기를 막는 핸들은 관측되지 않았다. ACL 요약으로 실행 토큰의 최종 유효 권한이나 샌드박스 집행 계층을 식별할 수는 없다. 쓰기 허용된 작업트리 스크래치는 이동이 성공했지만 정규 앱의 Windows Known Folder 대상은 바꾸지 않았다. 작성 PID `20152`만 종료한 뒤 새 PID `5400`에서 복구 제안 없이 정상 종료했다. `g091-hwp-boundary.log` SHA-256은 `6b4d083f2ce1c89b0bea7a3c526d7ce82e7225909f076cbc031ea718fd748859`다.

셋째 쪽 선택의 **복원 성공은 NOT_RUN**이다. 다음 실행의 전제는 같은 폐기 프로필의 복구 저장소에서 실제 제품 타이머가 기본 스냅샷과 선택 동반 파일을 게시할 수 있는 환경이다. 이후 소스의 업무 전환·왕복·삭제 시험과도 구분한다. ACL·레지스트리·OS 정책 변경, 운영 계정, 사용자 프로필, 새 빌드 및 원격은 수행하지 않았다.

```powershell
$run = 'build/task17/5fc25ea0'
$i = Get-Content "$run/installed.json" -Raw | ConvertFrom-Json
& ./scripts/Verify-NativeInstalledThirdPageRecovery.ps1 -Hwp:$hwp `
  -SourceRoot "$run/source" -InstallDirectory $i.install `
  -EditorSha256 $i.sha256.'jueony-editor-native.exe' `
  -DocumentCliSha256 $i.sha256.'jueony-doc.exe' -ScratchDirectory $scratch
```

로그와 스크린샷은 `build/task17/5fc25ea0/` 아래에 있다. HWPX `g091-hwpx-timer.log` SHA-256은 `36d86ad244c18f414537c191783e51314eda4813c091136590ee7f74b1add62b`, 같은 폴더의 `timer-timeout.png`는 `2c4f2279f866656349902407bfd02759ca2f76ade6a38083420a34a588e806a0`이다. 실행 종료 코드 `1`은 복구 미게시를 나타낸다.
