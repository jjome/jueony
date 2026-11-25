# NR-04/16 b3d52ebc 설치 GUI의 HWP·HWPX 탭 UIA

기준과 설치 제품 `b3d52ebc01b7e73cd47c9a6aec125428bd99981a`. 기존 정규 GUI SHA-256 `c0a0f7ba6393eb208185a820aa06bc8db212ed1144f8441a40dc2a639e59d215`. G061 성공 실행의 합성 `source.hwp`와 `target.hwpx`를 각각 새 폐기 폴더에 복사했다. 기존 `Select-File`, `Join-Path`로 구성한 Windows 절대경로 및 소유 창 검증을 사용해 1057의 일반 문서 열기로 같은 편집기에 두 번째 탭을 열었다.

| 순서 | Win32 탭 | 외부 UIA 페이지 텍스트 |
| --- | --- | --- |
| Left | 0 · source.hwp | 원본첫 |
| Right | 1 · target.hwpx | 대상첫 |
| Left | 0 · source.hwp | 원본첫 |

PID 14572, 편집기 HWND `0x16d060a`, 페이지 프록시 HWND `0x6d90426`. 키는 프로세스 소유 `SysTabControl32`에만 게시했다. 각 이동에서 이전 페이지 문자열이 철회됐고, 복귀한 HWP 문자열은 최초 문자열과 일치했다. 원본과 작업 사본의 SHA-256이 유지됐고 GUI는 코드 0으로 종료했다.

외부 PowerShell UIA 클라이언트는 페이지 문자열을 `Name`으로 제공했다. 세 단계 모두 `ValuePattern`은 지원하지 않았으므로 해당 패턴의 값과 읽기 전용 상태는 미확인이다. 실제 Ctrl+Tab, 물리 키보드·두벌식은 이 시험 범위 밖이다. 새 제품 빌드, 전역 키, ACL 변경, 공용 소스 수정은 없었다.

```powershell
& scripts/native-verification/Test-InstalledUiaKeyboardTabPair.ps1 -Editor $verifiedGui -Hwp $g061SourceHwp -Hwpx $g061TargetHwpx
```

원시 출력은 작업트리의 `build/rhwp-wrap/g098/uia-keyboard-tab-pair-b3d52ebc.log`다.
