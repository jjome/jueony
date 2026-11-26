# NR-26 38차 Windows 통합 검수 준비

기준 `d2f38ccd2c1093756d23ed0f7972d5c8965728cf`에 R01 `4f59c941a 8a982332f`, S015 `67db8c82b`, N005 `333254c6e d743f0a9d`, G038 `48d9751c0 ea7a69979`, G129 `3b74b8907 f22a06a1c`를 순서대로 충돌 없이 적용했다. 선행 N005 4×2를 재적용하지 않았다. 준비 소스 `6c568180f15f7217256e9184562a7df231153470`, 트리 `218b71d7c53b014de842df86ddaa48474413ac32`, `build/nr26/batch38-preparation/product.tar` SHA-256 `82d0da4d27aae5900a29cdde201d404d10074cb7f84dd28042c9e1cc1a76b603`.

별도 ref `codex/jueony-nr26-batch38-g038`에 `0641f6032`만 추가했다. 고정 소스 `bba8a48ae4980d0d2c6048c56fe2addb49a023a2`, 트리 `6e6853debae5056bed7c4beb0b3da6e4ffe9cb6d`, `build/nr26/batch38-g038/product.tar` SHA-256 `176f494a251ae19a23a5d644a42080f65d871ce10d9ea8ff76e42ae848f796a9`. 메뉴 296개, 중복 0, 1860은 SetZoomPercent. 37차 원시 로그·EXE·두 공식 ZIP과 38차 준비본을 포함한 1851개 SHA-256을 재대조했다. 새 G038 시료 원본과 읽기 전용 복사본은 HWP `1e60633a6094b1783e9090e4bf4397bb337cccd597488508f6e29737a95a7eae`, HWPX `6e52613695fb3b2226fba60d399ce4e874ffdc60b5019906b27805cc5ca82757`이다. 기존 37차 양형식 머리말과 한 폐기 시료 폴더에 복사했다.

예정 앱 표적은 지연 파일 선택 1, S015 정확 배율·한계 및 기존 쪽/폭 3, N005 양형식 2×4·4×4와 HWPX 4×2 5, G038 각주·머리말 양형식 및 본문 5로 14건이다. G129는 Windows 기본 feature `--test native_docx_table_copy`의 일곱 테스트 함수 전체를 준비했다. 두 실행기는 실제 EXE `--list`로 정확 이름을 찾을 예정이다. 구문 검사와 `git diff --check` 통과. R05 교정 후보와 #16 슬롯 종료 신호 대기 중으로, 이번 소스의 타입·링크·런타임은 미실행이다.
