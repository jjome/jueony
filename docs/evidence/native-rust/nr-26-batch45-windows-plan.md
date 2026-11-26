# NR-26 45차 Windows 검수 준비

기준 `348e5884e`. G038 `b1544adaa 04098f3c8 5322a3b0e`, N006 `d2ddab954`, G088 `6e7757fac`, G113 HWP 래퍼 증명 `e28cfbd65 ab675e796`를 순서대로 충돌 없이 적용했다. 준비 소스 `ea029cc92eeb10e40587f98f2bc616222b4fbbb8`, 트리 `74cb520cf18d26e3888a26d09138d534e3dd1fe7`, 아카이브 SHA-256 `635956f561edce7d641b1b6eed8fdf6a500e0bc85cb23c4dff4f36a0032bd450`.

`build/nr26/batch45-preparation`에 앱 13개 및 공식 257 래퍼 6개의 실행기를 준비했다. N006 새 HWP 형제 표적은 `n006_sibling_hwp_render_focus_and_word_approval_keep_exact_control`이며 HWPX 및 독립 부모를 대조한다. `g088_middle_section_master_line_macro_menu_round_trip`의 HWP/HWPX 중간 구역 바탕쪽 매크로, G038 정상·보호 평면 셀 및 이전 미주/본문, G113 HWP DocInfo의 raw delta 및 opaque/언어 순서 두 래퍼와 기존 HWPX 메뉴, N016 보존 대조를 포함한다. 실제 FQN은 실행 승인 뒤 바이너리 `--list`에서 확인한다.

44차 세 실패 로그, 기존 평면 셀 4개, 미주 등 안정 8개와 5da2d0b6 키트를 포함한 2906개 경로의 지문을 별도 보존 목록에 기록했다. 45차 실행 폴더의 평면 셀 파일은 새 정상·보호 양형식 지문을 받은 뒤에만 복사한다. PowerShell 구문과 Git 공백 검사 통과. #05 시료 및 공식 실행 슬롯 신호 대기 중이며 타입·링크·런타임은 미실행이다. HWP 신규 글꼴은 래퍼 증명 범위다.
