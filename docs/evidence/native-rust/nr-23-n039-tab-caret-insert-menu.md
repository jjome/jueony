# NR-23 N039 · 탭 인접 빈 캐럿 삽입 승인

기준은 `87e666c8`이다. 업무의 본문 선택 기록 메뉴에서 본문 탭 바로 옆 빈 캐럿에 한 일반 문자를 삽입할 수 있다. 새 문자에는 정의의 치환 값을 사용한다. 승인 화면에는 문단과 바이트 위치를 표시하고 전후 본문에 탭을 표시한다. 빈 캐럿에서 탭과 인접하지 않거나 값이 제어 문자 또는 여러 문자이면 거절한다. 기존 선택 치환 및 저장 스키마 1의 명령 형식은 유지한다.

재생은 저장한 전체 원문 및 정확한 캐럿 주소를 대조한다. 일회성 승인은 기존 편집기·문서 리비전 검사를 사용한다. 스타일은 적용 대상의 기존 편집 포트가 유지하며 기록에 별도 스타일 지문을 저장하지 않는다. 키 자동 기록이나 외부 호출은 추가하지 않았다. 기존 선택 기록 메뉴의 적용 뒤 기록 게시가 실패할 때의 정책은 이 변경 범위 밖이다.

## 재현

검증한 공식 엔진은 `14adbbf83c779371`과 패치 255개다. 기존 Windows GNU 엔진과 의존성 캐시로 작업 트리 안에 표적 하니스를 빌드한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-caret-insert'
& "$out/editor.exe" native_tab_adjacent_single_delete_keeps_tab_and_character_format --include-ignored --test-threads=1
& "$out/editor.exe" native_workspace_body_recipes_keep_names_templates_and_values_isolated --include-ignored --test-threads=1
~~~

첫 표적은 기존 삭제 회귀와 함께 HWP·HWPX의 탭 양옆 삽입을 검증한다. 승인 취소, 같은 형식 사본 재열기와 탭 및 주변 굵게·기울임, 원본, 단일 Undo, 원문이 바뀐 도메인 재생의 거절을 확인한다. 사본 경로는 기존 저장 API를 사용한다.

Win32 표적 두 개가 통과했다. 기준에 추가된 PDF 의존성은 기존 캐시에서 연결했고 래퍼와 라이브러리 산출물을 재사용해 하니스만 다시 빌드했다. 최종 빌드와 실행 로그는 위 출력 폴더의 `target-only.log`와 `run.log`다. 전체 Cargo 빌드는 실행하지 않았다.
