# G089 연습용 기본 업무 초안

기준은 b3d0c0a6이다. 업무 반복 치환 목록 하단에서 공문, 계획 또는 결과 보고 기본 초안을 선택한다. 각 기본 초안의 고정 필드는 읽기 전용이며, 변수는 한 줄에 이름=값으로 입력한다.

| 초안 | 필수 변수 |
| --- | --- |
| 공문 | title, recipient, request |
| 계획 | title, purpose, schedule |
| 결과 보고 | title, activity, outcome |

필수 입력 누락은 기존 변수 창에서 확인하고 공백만 입력한 값은 초안 생성 전에 거절한다. 승인 창은 준비된 초안의 본문을 표시한다. 승인 뒤 새 HWPX 경로에만 저장하고 기존 탭 경로로 연다. 기존 업무 정의와 문서에는 쓰지 않는다. 기본 초안은 합성 텍스트로 생성하며 출력 첫 줄에 연습용 기본 초안이라고 표시한다.

## Windows 표적

격리 데스크톱 권한으로 다음 검사들을 실행한다.

```powershell
$out = 'build/rhwp-wrap/nr23-g089'
& "$out/window-tests.exe" native_basic_drafts_review_save_and_reopen_hwpx --include-ignored --test-threads=1
& "$out/window-tests.exe" native_business_form_menu_saves_only_approved_new_paths --include-ignored --test-threads=1
& "$out/window-tests.exe" diagnoses_assignment_errors
```

초안 표적은 세 버튼과 필수값 입력, 승인 취소, 동명 대상 거절, HWPX 신규 저장, 새 탭, 별도 프로세스 재열기와 업무 저장 상태 보존을 확인한다. 기존 G133 표적은 기존 양식 경로의 두 형식과 원본 보호를 확인한다. 로그는 같은 디렉터리의 build.log와 desktop.log에 있다.

기관 원본 및 기관 등록·배포, 한컴 한글 서식 대조, 전체 설치 패키지는 이 범위에 포함하지 않았다.
