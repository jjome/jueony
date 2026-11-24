# NR-10/G108 본문 모양 복사 원자성

기준은 `780f029d`다. 레거시 `2a0a60fe`의 `format-copy-transaction.ts`와 `verify-format-copy-atomic.mjs`를 대조했다. 네이티브 편집 메뉴 1741은 원본을 캡처하고 1742는 선택 대상에 대해 확인 창을 연다. 적용 직전에 문서 소유자·버전과 선택 양 끝점 및 방향을 다시 대조한다.

원본과 대상은 한 문서의 같은 구역에 있는 일반 본문이어야 한다. 캐럿 또는 기존 선택의 시작 위치에서 문서 로컬 글자·문단 모양 ID를 읽는다. 적용은 UTF-8 경계와 모든 대상 문단을 먼저 검사하고 고정 엔진의 모양 ID 적용 명령을 호출한다. 글자 모양은 선택 문자에, 문단 모양은 범위가 포함하는 문단에 적용한다. 끝점이 다음 문단 시작인 경우 그 문단은 제외한다. 본문 텍스트와 적용된 ID 확인을 통과한 변경만 단일 Undo/Redo 항목으로 기록한다.

## Windows 재현

준비 엔진의 패치 254개를 대조했다. Windows GNU Rust 1.93.1, 비활성 데스크톱과 별도 임시 프로필을 사용한다.

```powershell
& 'build/rhwp-wrap/format-copy/editor.exe' native_body_format_copy_reviews_and_applies_as_one_edit_in_both_formats win32_menu_ids_match_only_genuine_menu_commands --test-threads=1 --nocapture
```

검사 로그는 `build/rhwp-wrap/format-copy/win32.log`에 있다. 물리 IME 입력, 한컴 한글 직접 비교, 표·특수 문서 영역 및 문서 간 서식 전달은 이번 검사 범위 밖이다.

최종 Win32 표적 2건과 추가 회귀 6건이 통과했다. 두 형식에서 역방향과 F3 선택의 실제 승인·취소 창, 잘못된 UTF-8 범위와 빈 범위, 다른 문서 및 바뀐 선택 거절, 여러 문단 동시 적용, 한 번의 Undo/Redo 후 재열기를 확인했다. 실패 바이트는 동일 재열기 문서의 호출 전후 인코딩을 비교했다. 취소 시 디스크 원본도 보존됐다. 추가 회귀 로그는 win32-regression.log에 있다.
