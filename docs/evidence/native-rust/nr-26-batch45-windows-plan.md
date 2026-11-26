# NR-26 45차 Windows 검수 준비

기준 `348e5884e`. G038 `b1544adaa 04098f3c8 5322a3b0e`, N006 `d2ddab954`, G088 `6e7757fac`, G113 HWP 래퍼 증명 `e28cfbd65 ab675e796`를 순서대로 충돌 없이 적용했다. 준비 소스 `ea029cc92eeb10e40587f98f2bc616222b4fbbb8`, 트리 `74cb520cf18d26e3888a26d09138d534e3dd1fe7`, 아카이브 SHA-256 `635956f561edce7d641b1b6eed8fdf6a500e0bc85cb23c4dff4f36a0032bd450`.

`build/nr26/batch45-preparation`에 앱 13개 및 공식 257 래퍼 6개의 실행기를 준비했다. N006 새 HWP 형제 표적은 `n006_sibling_hwp_render_focus_and_word_approval_keep_exact_control`이며 HWPX 및 독립 부모를 대조한다. `g088_middle_section_master_line_macro_menu_round_trip`의 HWP/HWPX 중간 구역 바탕쪽 매크로, G038 정상·보호 평면 셀 및 이전 미주/본문, G113 HWP DocInfo의 raw delta 및 opaque/언어 순서 두 래퍼와 기존 HWPX 메뉴, N016 보존 대조를 포함한다. 실제 FQN은 실행 승인 뒤 바이너리 `--list`에서 확인한다.

44차 세 실패 로그, 기존 평면 셀 4개, 미주 등 안정 8개와 5da2d0b6 키트를 포함한 2906개 경로의 지문을 별도 보존 목록에 기록했다. 45차 실행 폴더의 평면 셀 파일은 새 정상·보호 양형식 지문을 받은 뒤에만 복사한다. PowerShell 구문과 Git 공백 검사 통과. #05 시료 및 공식 실행 슬롯 신호 대기 중이며 타입·링크·런타임은 미실행이다. HWP 신규 글꼴은 래퍼 증명 범위다.

## 실제 실행

고정 `ea029cc92eeb10e40587f98f2bc616222b4fbbb8`에서 `build/nr26/batch45-preparation/run-core-approved.ps1 -IsolatedSlotConfirmed`를 실행했다. 공식 257 Windows GNU 일반·격리 타입, 단일 앱 링크 및 앱 드라이버 종료 0. 실제 등록 정확 **13/13 통과**. G038 정상·보호 평면 셀 HWP/HWPX와 미주·본문 대조, N006 HWP/HWPX 형제 경계, G088 양형식 중간 구역 바탕쪽 매크로, N016 및 G113 HWPX 대조가 포함된다.

`run-file.ps1`의 공식 257 래퍼 시험 크레이트 빌드가 종료 101이었다. G113 시험 전용 `body_fonts_hwp_proof.rs:50,52,53,61`에서 `face_start`·`face_end`가 미정의되어 E0425 네 건이 발생했다. 해당 빌드를 공유하는 여섯 래퍼 표적 모두 미실행이다. 44차 래퍼 결과 및 #05의 별도 양형식 결과는 그대로 보존한다.

새 평면 셀 원본과 읽기 전용 복사본의 SHA-256을 대조했다. 정상 HWP `4cda1151775b11a48d726c3dff74c018b625e08487df34789b6788c7e1a189f8`, HWPX `497998b128f77a6a3b454c882e6309e31b5de698080e313cfad98ebc6ed5fbc4`. 보호 HWP `f1d96daa2bdd76cbae9f0cdfd1413f2739fe81305b9f1352208dd65a90cdb7dc`, HWPX `a6be24d8140b514d61a318e1b2250c92e85665670869add2960479cd5195adc2`. 이전 G038 머리말·각주·미주·꼬리말 여덟 사본과 결합했으며 44차 실패 원본은 별도 유지했다. 앱 및 래퍼 종료 뒤 보존 경로 2910개와 시료 사본 20개는 지문 차이 0이었다. 실제 한글 2024, 실계정, 장치와 운영 설치 미실행.

| build/nr26/batch45-preparation 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 533e399e1407e2c872156bbe4ad68997beb49cfd8d13e38390836fa58f7571b1 |
| app-results.json (FQN·종료 코드·출력 지문) | 1156669456d11ccdaae581bb5419420356b1d98a2a7cd239eec28c1c463451d0 |
| optional-wrapper.stderr.log | eaf1610be6d5f7fcf56d0b22921a8944df0f426a67d6d1d33deb816b48109538 |

## 별도 G018 보조 대조

`run-g018-controls.ps1`에서 같은 격리 EXE의 SHA-256과 등록명을 확인했다. 표 텍스트 왕복, 손실 안내 이후 동형식 저장, Agent 영수증 이력·저장, 승인 편집의 단일 업무 이벤트가 각각 정확 1건씩 통과하여 **4/4**다. 새 링크나 G018 새 제품 변경은 없었다. 로그는 `build/nr26/batch45-preparation/g018-controls`, FQN·종료 코드·지문 파일 `results.json` SHA-256 `9824bded999056711ccc527bec0abb7d817009461dc1e4941cd45b909ced2550`. 45차 본래 표적과 별도 집계했다.
