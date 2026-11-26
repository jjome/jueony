# NR-12 N007 1846 세로 병합 표 가운데 빈 행 삭제 승인

기준 `b963d34509b5d4782bafcffde2ad16dba12d8ad5`, 전용 ref `refs/heads/codex/n007-ai-reverse-b963d3450`. 1846은 같은 한 쪽의 왼쪽 세로 병합 3×2에서 오른쪽 가운데 빈 단일 셀만 삭제할 수 있다. [G098 수동 검수](nr-12-g098-vertical-reverse-win32-2b632e715.md)에서 확인한 공개 행 삭제 포트를 재사용한다.

로컬 확인창에 파일 이름·쪽·행·열과 빈 셀, 원본과 예행 사본의 병합·독립 행 실측 높이를 보여준다. 사본을 같은 형식으로 저장·재열어 렌더가 일치해야 승인을 준비한다. OpenAI 모델에는 고정 지시와 슬롯 0만 허용한다. 원문·파일·좌표·높이는 보내지 않는다. N045 전송 동의 후 별도 편집 승인이 필요하다. 기존 승인 포트에서 탭·업무·TSF·셀·개정·파일 신원과 읽기 전용 상태를 확인한다. 1823 반복 제목 삭제와 1842 삽입 지시/메뉴가 따로 유지된다.

## 재현

`build/n007-ai-reverse-win32/build.ps1`은 고정 256패치 엔진, Windows GNU 오프라인 캐시, 3.8GiB 이상과 다른 컴파일이 없는 단일 링크를 사용한다. `run.ps1`은 격리 데스크톱, 합성 HWP/HWPX, 폐기용 프로필과 localhost OpenAI 응답으로 다음 필터를 같은 바이너리에서 실행한다.

- `native_openai_n007_vertical_reverse_binary`, `native_openai_n007_vertical_reverse_xml`
- `native_openai_n007_vertical_merge_row`, `native_openai_n007_delete_first_body_row`, `native_openai_n007_first_body_row_menu`
- `native_openai_a037_empty_row_delete_menu`, `native_g098_vertical_rows_dispatch_and_round_trip`, `win32_menu_ids_match_only_genuine_menu_commands`

실제 공급자·계정과 다쪽·복합 병합은 범위 밖이다.

## 실행 결과

구현 `c77d6457d3c2d568be30248da3a5e6993c8467b3`. 최종 단일 링크는 가용 4,993,937,408바이트에서 시작했다. `relink.ps1`과 `run-final.ps1`으로 최종 검증했다.

두 형식에서 원본 3×2의 병합 7,600 및 삭제 행 2,800 HWPUNIT, 저장 재열기 후 병합 4,800 및 독립 행 2,000·2,800 HWPUNIT가 로컬 확인창과 일치했다. 위·아래 행, 내용이 있는 셀, 높이가 다른 가운데 행, 보호 이웃·잠긴 표는 전송 전에 거절했다. 파일 잠금·읽기 전용 전환·동일 바이트 교체·업무 전환/보호·탭/선택 이동, 전송/편집 취소, 중복 호출 및 위조 슬롯·좌표·값도 원본과 Undo를 유지했다. 정상 승인에서 같은 형식으로 저장해 재열고 이웃 글자·서식과 표 위치를 확인했다. Undo 한 번으로 원래 페이지를 복구했고 두 번째 Undo는 무변경이었다.

최초 합성 검수는 TSF 조합 중 완료 `WM_TIMER`가 연기된 상태로 다음 명령을 보내 기존 요청 취소 창에서 멈췄다. 조합 중 worker는 완료됐지만 요청으로 남고, 편집 검토와 `file_prompt`는 없었다. 조합 종료 함수의 반환은 선택 복원 여부라 이를 상태로 간주한 첫 재검수 단언도 수정했다. 최종 양형식 검수는 조합 상태를 직접 대조하고, 종료 후 같은 완료 타이머를 전달해 검토에서 취소한 뒤 worker·review·file_prompt가 모두 해제되는 것을 확인했다. 다음 새 요청도 열고 응답을 받은 뒤 취소했으며 편집이나 Undo는 생기지 않았다. 이 진단에 제품의 공통 TSF 수명 코드 변경은 필요 없었다.

최종 여덟 필터가 모두 통과했다. 1842·1821·1823, A037, G098 수동, 메뉴 ID 매핑을 포함한다.
- n007-ai-reverse-final.exe SHA-256 f961dbe4ea12c1687520de3f3a74d4a4d73228b891359ae9411ba8d3538a5d65
- verified-link.log SHA-256 082592e3f6d41a7204c3c05aa176def71c6da406ff1295cabfbe957c7511e706
- verified-run.log SHA-256 2095d5302e465922147e220c0389f7a923ea0c1509a23097f04b3c220798aef8
- final-native_openai_n007_vertical_reverse_binary.log SHA-256 1a31dc9afc4e11e58362f79263e465314fd38fd78313f75a0ebab1aba4f7630e
- final-native_openai_n007_vertical_reverse_xml.log SHA-256 675a63761e2cfd6609046d99c96d32e99c04598d1e562e56946231faf940833e
