# NR-23 N039 · 마지막 문단 두 줄 붙여넣기 서식 검증

기준은 `acc51bb7`이다. Windows GNU 래퍼 표적은 기존 255패치 엔진 `14adbbf83c779371` 오프라인 캐시를 사용했다. 현재 기준의 새 시험은 합성 HWP·HWPX 각각에 대해 명시 LTR과 RTL, 이름 있는 사용자 문단 스타일, 기존 본문의 굵기·기울임 혼합을 넣고 마지막 캐럿에 두 줄을 붙인다. 활성 문서와 같은 형식으로 인코딩한 뒤 다시 연 별도 엔진에서 정확한 두 문단 원문, 문단 스타일 ID·이름과 문단 모양 ID·방향, 기존 본문의 모든 Unicode 스칼라에 해당하는 글자 모양 ID를 대조했다. 새로 입력된 글자의 서식과 임의 문서의 모든 서식 속성은 이 시험 범위 밖이다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-paste-style'
& "$out/wrap-tests.exe" paragraph_direction_tests --test-threads=1
& build/rhwp-wrap/nr23-n039-atomic-rollback/lib-tests.exe recorded_edit_rolls_back_post_paste_validation_error --test-threads=1
& build/rhwp-wrap/nr23-n039-atomic-paste/editor.exe native_final_paragraph_two_line_paste_is_not_a_single_range_recording --include-ignored --test-threads=1
~~~

현재 기준의 래퍼 시험 2건과 기존 캐시의 앱 시험 각 1건이 통과했다. 앱 바이너리는 각각 원복 후보와 이전 Win32 검증 기준에서 링크됐다. 전자는 편집 후 검증 오류의 기록 게시 미호출, 바이트·레이아웃·리비전 및 Undo/Redo 복원을 확인한다. 후자는 별도 파일 저장과 재열기, 다른 굵기를 가진 결과 사본의 게시 거절, 입력 파일 불변과 단일 Undo를 확인한다. 새 래퍼 표적은 인코딩과 재파싱을 별도 엔진에서 실행했으며 새 프로세스 기동은 포함하지 않는다. 빌드 스크립트와 네 로그는 위 무시 경로에 있다.

## 적용 허용 범위 제안

초기 허용은 같은 형식으로 재열 수 있는 단일 구역의 마지막 일반 본문 문단 끝, 정확히 두 개의 비어 있지 않은 일반 텍스트 줄, 명시 LTR 또는 RTL로 제한한다. 승인 입력에는 편집기·리비전·형식, 대상 문단 주소와 정확한 원문, 문단 스타일/모양과 방향, 기존 문자 모양의 순서가 들어간다. 임시 사본에서 산출한 두 문단의 같은 증거를 저장 후 재열어 비교하고 승인 대상에 적용할 때 다시 대조한다. 문서 간 비교를 도입한다면 로컬 ID에 더해 참조된 스타일 및 모양 자체의 동등성도 확인해야 한다. 주소·리비전·서식이 모호하거나 결과가 다르면 기록 게시 전에 오류를 반환해 기존 체크포인트로 복원한다.

문서 전체를 대상으로 하는 승인 지문, 새로 추가된 문자의 서식, 동일 서식 검증을 Win32 승인으로 끝까지 관통하는 표적은 후속 조건이다. 스키마 및 업무 메뉴는 이 커밋의 변경 범위 밖이다.
