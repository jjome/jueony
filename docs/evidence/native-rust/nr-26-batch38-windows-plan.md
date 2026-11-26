# NR-26 38차 Windows 통합 검수 준비

기준 `d2f38ccd2c1093756d23ed0f7972d5c8965728cf`에 R01 `4f59c941a 8a982332f`, S015 `67db8c82b`, N005 `333254c6e d743f0a9d`, G038 `48d9751c0 ea7a69979`, G129 `3b74b8907 f22a06a1c`를 순서대로 충돌 없이 적용했다. 선행 N005 4×2를 재적용하지 않았다. 준비 소스 `6c568180f15f7217256e9184562a7df231153470`, 트리 `218b71d7c53b014de842df86ddaa48474413ac32`, `build/nr26/batch38-preparation/product.tar` SHA-256 `82d0da4d27aae5900a29cdde201d404d10074cb7f84dd28042c9e1cc1a76b603`.

별도 ref `codex/jueony-nr26-batch38-g038`에 `0641f6032`만 추가했다. 고정 소스 `bba8a48ae4980d0d2c6048c56fe2addb49a023a2`, 트리 `6e6853debae5056bed7c4beb0b3da6e4ffe9cb6d`, `build/nr26/batch38-g038/product.tar` SHA-256 `176f494a251ae19a23a5d644a42080f65d871ce10d9ea8ff76e42ae848f796a9`. 메뉴 296개, 중복 0, 1860은 SetZoomPercent. 37차 원시 로그·EXE·두 공식 ZIP과 38차 준비본을 포함한 1851개 SHA-256을 재대조했다. 새 G038 시료 원본과 읽기 전용 복사본은 HWP `1e60633a6094b1783e9090e4bf4397bb337cccd597488508f6e29737a95a7eae`, HWPX `6e52613695fb3b2226fba60d399ce4e874ffdc60b5019906b27805cc5ca82757`이다. 기존 37차 양형식 머리말과 한 폐기 시료 폴더에 복사했다.

예정 앱 표적은 지연 파일 선택 1, S015 정확 배율·한계 및 기존 쪽/폭 3, N005 양형식 2×4·4×4와 HWPX 4×2 5, G038 각주·머리말 양형식 및 본문 5로 14건이다. G129는 Windows 기본 feature `--test native_docx_table_copy`의 일곱 테스트 함수 전체를 준비했다. 두 실행기는 실제 EXE `--list`로 정확 이름을 찾을 예정이다. 구문 검사와 `git diff --check` 통과. R05 교정 후보와 #16 슬롯 종료 신호 대기 중으로, 이번 소스의 타입·링크·런타임은 미실행이다.

## 최종 R05 입력

G038 준비 근거 `d9bb846c3`에서 R05 `df6cc85a0 5c48d5b2a 2a74ac636 92931e5b5`를 적용한 중간 소스는 `5468a61b53e13da4089aab1f6cfd1a78290f8075`이다. 별도 `codex/jueony-nr26-batch38-final`에 `59b229ecc`만 추가했다. 최종 소스 `ebe76ca90dfb81514c1d14cdab4b0262dee03c82`, 트리 `253f3dccac129afb6aaf0d8908cd3a2975616c66`, `build/nr26/batch38-final/product.tar` SHA-256 `be24258a3245226ef55556a56816f3dbf7c3ee73f22d1a7227a5e68be967a6a9`. 메뉴 파일은 G038 준비 소스와 동일하며 ID 296개 중복 0을 유지한다. 이전 실행·두 ZIP·준비 스냅샷을 포함한 1890개 및 이번 시료 사본 12개의 지문을 재대조했다.

앱 원래 14건에 보호 원본 HWP/HWPX, 새 보호 사본 HWP/HWPX, 일반 저장·실패·재바인딩 양형식 대조를 추가해 19건이다. 기본 G129 파일 7건과 별도 기본 라이브러리 `file_storage::protected_original_save_preserves_or_reports_uncertain_commit_in_both_formats`, `workspaces::store::tests::protected_original_approval_rechecks_owner_and_permission_without_chat_revision`도 준비했다. 라이브러리 실행기는 Windows 폴더 이름에 모듈 경로를 넣지 않는다. 실제 EXE 등록과 정확 실행 건수는 슬롯 인계 이후 확인한다. 스크립트 구문 검사와 `git diff --check` 통과. 타입·링크·런타임은 미실행이다.
