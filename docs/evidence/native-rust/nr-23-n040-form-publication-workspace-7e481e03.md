# NR-23 N040 · 양식 사본 게시 동안 업무 고정

기준 `7e481e0372187ab00b1682d76390688f5b6c9315`. 붙임 제목은 승인한 본문에 삽입되는 합성 텍스트다. 기존 양식 사본 검증은 목록·검토·저장 선택을 지나는 탭·업무·원본 변경과 동형식 재열기, 별도 붙임의 보존을 다룬다. [52차 준비 범위](nr-26-batch52-windows-preparation.md), [늦은 승인](nr-23-n040-form-late-approval.md), [붙임 제목](nr-23-n040-basic-draft-enclosure.md)

마지막 업무 확인은 저장 직전의 읽기 스냅샷이었다. 다른 창이 업무 writer 잠금을 보유한 상태에서도 양식 파일 게시를 시작할 수 있었고, 최종 확인과 게시 사이에 활성 업무가 바뀌는 것을 막지 못했다. 사본 게시에 기존 `guard_workspace_activation`을 사용한다. 저장 경로를 고르고 원본을 재확인한 뒤 잠금을 잡아 같은 업무·개정을 확인하며, 파일 저장이 끝나면 새 탭을 열기 전에 놓는다. 일반 초안, 원본 저장, 문서 잠금의 의미는 그대로다.

기존 합성 HWP/HWPX 표적에서 양식 검토 응답을 보내기 직전에 별도 저장소 핸들이 업무 잠금을 잡는다. 실제 저장 경로 선택 후 게시가 거절되고 사본 없음·원본 SHA·개정 보존을 확인한다. 잠금 해제 뒤 기존 성공과 같은 형식 재열기·다른 붙임 보존을 대조한다.

```powershell
& $testExe --exact window::window_form_copy_test::native_business_form_menu_saves_only_approved_new_paths --include-ignored --test-threads=1 --nocapture
```

`git diff --check` 통과. Cargo·링크·HWND 및 외부 요청은 수행하지 않았다. 기관 공식 양식과 실제 결재·첨부 전송은 해당 기관의 양식·정책과 승인 환경이 필요하며 이 후보의 범위 밖이다.
