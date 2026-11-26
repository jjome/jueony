# NR-11 G039 깊이 1 중첩 셀 메뉴 1852 후보

기준 `2df1ec6feaa0fb4f3459a846fab286d1130b9aac`. 기존 1852의 본문·머리말·각주 경로는 중첩 셀을 편집할 수 없다. 새 경로는 현재 깊이 1 중첩 셀의 빈 캐럿/정확 주소에서 선택 스타일을 읽는다. 확인 창은 바깥과 안쪽 셀의 행·열, 이름·ID, 전후 정렬을 표시한다. 승인 후 기존 활성 편집기·탭·업무·파일 지문과 리비전, 셀 경로·캐럿·모양 ID를 다시 대조한 뒤 기존 단일 편집 이력으로 반영한다.

랩퍼가 구역 전체를 훑어 보호된 외부 셀까지 포함한 스타일 참조를 센다. 한 쪽·한 구역, 유일하게 상속하는 평문 중첩 셀 문단과 저장 줄 한 개로 제한한다. 선택 소유의 보호·병합·잘못된 주소, 다른 상속 소유, 모호한 렌더, 미해석 기록·복합 제어·캡션은 지원하지 않는다. 전체 구역·리소스를 사본과 같은 형식 재열기에서 대조하며 대상의 텍스트 런만 같은 거리만큼 가로로 이동해야 한다.

읽기 전용 공식 257 링크에서 `rhwp::nested_cell::tests::g039_`를 실행했다. 기존 전파, 신규 HWP·HWPX 래퍼 3건 모두 통과했다. 두 형식에서 저장 줄과 직접 글자, 이웃 및 보호된 외부 셀, 렌더·같은 형식 재열기, 원본 변경 없음, 잘못된 모양·보호 거절과 체크포인트 원복을 확인했다. 최종 후보 4936e5e82는 유휴 슬롯에서 재실행하여 래퍼 3건과 합성 시료 내보내기 1건 모두 통과했다. 메타데이터 전용 래퍼·앱 라이브러리·격리 앱 시험도 모두 종료 0이다. 기존 엔진, main, 원격은 그대로다.

재현 스크립트 및 통과 로그 `build/g039-nested-direct/run.ps1`, `run.log`. 현재 구성의 합성 입력은 `rhwp::nested_cell::tests::g039_export_nested_style_fixtures --exact --ignored --test-threads=1`로 빈 `JUEONY_G039_SYNTHETIC_FIXTURES`에서 만든 `nested.hwp/.hwpx`를 사용한다. 정확 HWND 표적은 각각 별도 프로세스에서 `--exact --ignored --nocapture --test-threads=1`로 실행한다.

- `window::window_body_style::g039_win32::g039_native_nested_style_alignment_hwp`
- `window::window_body_style::g039_win32::g039_native_nested_style_alignment_hwpx`

HWND 시험에는 실제 좌표로 캐럿 선택, 1852 승인·취소, 다른 탭 거절, 단일 Undo/Redo, SaveAs 재열기와 원본 보호 단언이 있다. 시료 폴더는 build/g039-nested-direct/menu-fixtures이며 nested.hwp SHA-256은 c9c96755576e50f9f1755f7651881cf6f6561dcdecc940037433cd167d2ac0b3, nested.hwpx는 dae66bf1e2141b5357f690c396267f515d87e47804e0d722b5780661fd63da68이다.

`095eefb46`의 33차 Windows 검수에서 중첩 셀, 직속 각주, 머리말, 본문이 HWP와 HWPX 모두 통과했다. 전후 합성 원본의 지문은 같았다. [33차 Windows 검수](nr-26-batch33-windows-verification.md)
