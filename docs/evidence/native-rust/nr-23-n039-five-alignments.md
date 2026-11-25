# NR-23 N039 다섯 본문 정렬의 기록·재생

기준 475772559f2ad908cbbe1cf95c0d9de260d73612. 체크리스트의 다섯 정렬 문구와 레거시 예시를 대조했다. 예시에 다섯 전체 목록이 없어 가운데·왼쪽·오른쪽·양쪽·배분을 사용했다. 나눔은 후속 범위다.

업무 반복 치환 목록의 문단 정렬 기록에서 목표를 고를 수 있다. 기존 가운데 명령은 스키마 7로 기록한다. 네 목표에는 문단 주소, 원문, 이전 정렬과 목표를 포함하는 스키마 15를 사용한다. 기존 승인 창에 실제 전후 정렬을 보여 준다. 재생에는 같은 문단·리비전·파일 신원과 편집 권한을 재검사하는 기존 공통 포트를 사용한다.

기존 오프라인 캐시로 격리 Windows 러너만 빌드했다. build/rhwp-wrap/nr23-n039-five-alignments의 lib.ps1 및 bin.ps1로 재현한다. editor-tests.exe에 아래 표적별로 --include-ignored --test-threads=1 --nocapture를 넘겼다.

- native_center_paragraph_recipe_replays_with_one_undo 통과. HWP·HWPX에서 실제 메뉴의 다섯 정렬 기록/재생 승인과 취소, 같은 형식 사본 재열기, 한 단계 Undo 및 원본 보존을 확인했다. 기존 가운데 기록 스키마, 타 탭·잘못된 문단·오래된 승인 거절도 기존 표적에서 확인했다. 첫 실행의 합성 시료는 기존 기록 이름 보호에 걸렸으며 이름을 분리한 후 통과했다. run-retry.log.
- bound_workspace_rejects_direct_input_and_a_macro_prepared_before_lock 통과. 기존 본문 반복 치환의 승인 후 보호 경계를 재검증했다. 추가 네 정렬의 실제 모달 각각에 파일 교체나 늦은 잠금을 주입하는 검수는 미실행이다.
- native_final_two_line_json_exchange_uses_review_and_protects_files 통과. 기존 두 줄 JSON 교환을 재검증했다. 다섯 정렬의 별도 JSON 교환과 AI 요청 연결은 후속이다.
