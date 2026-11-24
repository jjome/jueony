# NR-12 N003 병합 주 셀의 내부 분할 승인

기준은 `fc9a53c9`다. 합성 내부 호출은 단일 슬롯 0만 받는다. Preview가 현재 화면의 가로 병합 주 셀을 캡처하며, 호출 자체는 문서 주소나 임의 범위를 받지 않는다. 기존 단순 병합 문단 조회와 분할 포트가 모두 허용하는 일반 본문 표를 대상으로 한다. 덮인 좌표, 일반 셀, 세로·복합·중첩 구조 및 지원 범위 밖의 문단은 대상에서 제외한다.

검토 전후에 편집기 식별자, 구조 선택, 표시 쪽, 리비전, 저장 형식, 연결 파일의 경로·지문과 현재 직렬화 지문을 대조한다. 기존 승인 controller가 확인 메시지를 발행하고 한 번만 소비한다. 미승인 메시지는 편집을 실행하지 않는다. 모달은 대상 쪽·행·열과 주 셀 문단 보존을 표시한다.

승인 뒤 기존 같은 형식 사본 보호로 복사본에 분할을 먼저 적용한다. 사본 저장·재열기 조판 및 디스크 원본을 확인한 다음 활성 문서를 변경한다. 활성 문서의 결과 쪽 검증도 Undo 기록 전 실행한다. 실패하면 편집 체크포인트를 복구하며 성공에는 한 단계만 기록한다.

## 검증

HWP·HWPX 실제 창에서 합성 슬롯·다건 요청 거절, 미승인 적용 메시지, 취소, 다른 셀·탭·리비전 및 승인 뒤 원본 파일 변경을 검사했다. 성공한 사본을 다시 열어 격자와 주 셀 두 문단·이웃을 대조했고, 한 단계 Undo로 병합을 복원했다. 별도 합성 고장은 분할한 사본의 저장과 활성 문서의 결과 쪽 검증을 각각 중단시켰다. 두 경우 모두 활성 문서 직렬화 바이트와 Undo 상태를 대조했다.

```powershell
$qa = 'build/rhwp-wrap/n003'
& "$qa/editor.exe" native_agent_split_primary split_primary_copy_failure native_agent_point_bookmark_delete_approval native_merged_primary_paragraph native_table_span_menus nested_horizontal_span_menus --include-ignored --test-threads=1 --nocapture
```

**Windows 표적 6건 통과, 실패 0건.** 실행 파일과 `win32.log`는 `build/rhwp-wrap/n003`에 있다. 준비 엔진 `51a97fdb577378f1`과 254개 패치 해시가 일치했다. 비활성 Win32 데스크톱과 worktree 내부 폐기 프로필을 사용했다.

실제 제공자 전송, 공개 도구 스키마, 사용자 AI 메뉴, 복합 표, 독립 한컴 한글, 전체 Cargo와 일반 릴리스는 이번 내부 포트 검증 범위 밖이다.
