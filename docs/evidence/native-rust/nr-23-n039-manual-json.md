# NR-23 N039 본문 단일 범위·정렬 JSON 교환

기준 96402467. 업무 매크로 목록의 새 두 버튼은 기존 Shell JSON 파일 선택과 가져오기 승인을 사용한다. 교환 파일은 전용 종류·버전과 업무 번호, 이름, 허용된 단일 명령을 담는다. JSON은 오프라인 교환물이므로 재생에 필요한 원문과 치환문을 포함한다. 가져올 업무에 같은 이름의 정의가 있어야 하며 기존 기록에는 덮어쓰지 않는다. 가져오기 승인 뒤 동일 파일 ID와 SHA-256을 확인하고, 파일 핸들과 정의 잠금을 게시까지 유지한다. 내보내기는 업무 기록 변경을 재확인하고 독점 생성하며 기존 대상을 보존한다. 로컬 기록 스키마 1/7/15 및 두 줄 교환 형식은 유지한다. 기존 두 줄 내보내기와 겹치던 정렬 선택 컨트롤을 새 행으로 옮겼다.

전용 오프라인 Windows 검수 러너를 build/rhwp-wrap/nr23-n039-json의 lib.ps1, bin.ps1로 빌드했다. editor-tests.exe에 아래 개별 표적과 --include-ignored --test-threads=1 --nocapture를 사용했다.

- native_manual_json_exchange_replays_in_both_formats 통과. HWP·HWPX에서 일반 본문 단일 범위, 가운데와 오른쪽 정렬의 실제 메뉴 가져오기·취소·검토 중 변경 거절, 내보내기·취소·기존 대상 보호, 승인 재생·같은 형식 재열기·원본 보존을 확인했다.
- native_final_two_line_json_exchange_uses_review_and_protects_files와 native_center_paragraph_recipe_replays_with_one_undo 통과. 기존 두 줄 JSON 경계와 스키마 7/15 다섯 정렬의 메뉴·재열기·Undo를 재검증했다.

각 실행 로그 파일명은 표적명에 .log를 붙인 값이다. 추가 짧은 명령의 AI 요청 연결은 별도 후보에 남는다. 로컬 교환 JSON을 모델에 넘기는 경로는 추가하지 않았다. 모델 요청 전용 DTO는 슬롯과 명령/정렬 종류만 직렬화하고, 모의 응답은 필드·순서·길이까지 승인 계획과 일치해야 한다. 일치 응답에도 현재 파일·범위·업무를 기존 로컬 승인으로 검사한 뒤 적용하는 경계가 필요하다.
