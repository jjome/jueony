# NR-04/16 1838b81b 설치 GUI의 키보드 탭과 페이지 UIA

기준 및 설치 제품 `1838b81b`. 기존 정규 GUI SHA-256 `fea2b585be1ed66c77c8b7ac6984ccb08861a6ef749479e1e72a98dac8e68680`, 매니페스트 `df138f33e19f255c1506088695e27f2fff2653a5309cb02e2841419a7b949260`. 제품·캐시를 새로 빌드하지 않았다.

폐기 프로필에서 합성 HWP와 HWPX를 각각 열었다. 각각 같은 창에 일반 메뉴로 빈 문서 탭을 추가한 뒤, 프로세스 ID가 일치하는 실제 `SysTabControl32` HWND로 Left→Right→Left 키 메시지만 게시했다. Win32 선택 인덱스는 0→1→0이었다. 각 단계에서 같은 소유 편집기와 페이지 프록시, UIA 네이티브 HWND 및 PID를 확인했다. 두 프로세스는 정상 종료했고 원본 지문이 일치했다.

| 형식 | 원본 및 복귀의 UIA 텍스트 | 빈 탭의 UIA 텍스트 |
| --- | --- | --- |
| HWP | `AAAB · BABB · 후속 본문` | 빈 문자열 |
| HWPX | `가😀다 · 본문 유지 · 꼬리 그대로` | 빈 문자열 |

외부 PowerShell UIA 클라이언트에서 `Edit` 프록시는 페이지 문자열을 `Name`으로 반환했고 `ValuePattern`은 지원하지 않았다. 같은 프로세스에 붙인 기존 Rust UIA 시험의 `현재 쪽 텍스트` 이름 및 읽기 전용 `ValuePattern`과 관측 경계가 다르다. 원인은 이 시험만으로 확정할 수 없다.

## 미완료 경계

동일 HWND의 두 파일 있는 탭을 만들기 위한 Shell 진단에서는 파일명 Edit에 경로를 보내고 확인을 게시했지만, 소유 파일 열기 창이 남고 탭 수는 1이었다. 폐기 프로필 최근 문서 초기화 대조에서도 메뉴가 비어 있었다. 따라서 **동일 창 HWP→HWPX→HWP** 쌍은 미검증이다. 개인 데스크톱 입력을 공유하지 않는 Ctrl+Tab 진단은 `CreateDesktopW`가 오류 5로 거절되어 키 게시 전에 중단했다. 최종 시험은 관리되는 설치 프로세스와 소유 컨트롤에만 메시지를 게시했다. 물리 키보드·두벌식은 미실행이다.

```powershell
& scripts/native-verification/Test-InstalledUiaKeyboardTabs.ps1 -Editor $verifiedGui -Hwp $syntheticHwp -Hwpx $syntheticHwpx
```

합성 HWP는 A005 API 시료, HWPX는 `apps/editor-native/tests/fixtures/story.hwpx`다. 최종 로그는 이 작업트리 `build/rhwp-wrap/g098/uia-keyboard-tabs-1838b81b.jsonl`에 있다.
