# NR-04/16 네이티브 편집 메뉴 Esc 후 키보드 포커스

검토 기준 `39f032e1e2eb5ade0d13559e05ec689a6fefd804`. 기존 모달과 TSF 콜백 시험과 별개로, 일반 편집기 메뉴의 Win32 메뉴 루프와 실제 스레드 키보드 포커스를 관측했다. 기존 포터블 GUI `5583959d36f2cd6f9d95b509210d962016ca5e5a`와 SHA-256 `8a431355e073372b0667f3fa60d358d5c332cccc45d6fd9114eb928a0b46a858`를 사용했다. 두 기준 사이 메뉴 등록, 창 및 탭 소스가 동일했다. TSF 라우팅 소스에는 차이가 있으므로 이 증거는 Win32 포커스 검사까지 적용한다. [기존 설치 근거](nr-26-5583959d-installed-docx-gui.md)

빈 폐기 Windows Known Folder에서 양형식 합성 파일을 각각 실제 편집기로 열었다. HWND 소유 PID와 열린 파일명이 창 제목에 표시되는지 검증했다. 해당 HWND에 `SC_KEYMENU`의 편집 메뉴 키 `E`를 게시하고 `GetGUIThreadInfo`로 메뉴 소유와 `GUI_INMENUMODE`를 확인했다. 첫 Esc 뒤에도 메뉴 모드가 유지됐다. 두 번째 Esc 뒤에는 플래그가 0이고 키보드 포커스가 원래 편집기 HWND였다. 양형식 모두 원본 SHA-256과 GUI 정상 종료를 확인했다. 포커스 이탈 결함은 재현되지 않았다.

| 형식 | 메뉴 전 포커스 | 메뉴 소유 | 두 번째 Esc 뒤 포커스 |
| --- | --- | --- | --- |
| HWP | `0x6ff058e` | `0x6ff058e` | `0x6ff058e` |
| HWPX | `0x5c00254` | `0x5c00254` | `0x5c00254` |

```powershell
& scripts/native-verification/Test-InstalledMenuEscapeFocus.ps1 -Editor $verifiedGui -Hwp $syntheticHwp -Hwpx $syntheticHwpx
```

합성 입력은 [A005의 API 시료](nr-12-a005-installed-protected-range.md)를 사용했다. 실행 JSONL은 작업트리의 `build/rhwp-wrap/g098/menu-escape-focus-final.jsonl`에 있다. 첫 실행은 Esc 한 번만으로 메뉴 루프 종료를 기대해 HWP에서 시간 초과했다. 두 단계로 관측한 최종 실행은 두 형식 모두 통과했다. 새 제품 빌드, 공유 캐시·대형 링크, 전역 키보드 입력, 실제 두벌식과 UIA 이름 검사는 수행하지 않았다.
