# NR-26 103차 중앙 Windows 검수

B102 기준 `3a9732082b8f4981eda922fdb00483ca079899a8`, 103차 동결 `d5cbd85355f0ebb32b4ad099ae29a80f78218ac0`, 트리 `a885fd8d9af3f73b78bc15ccdb3609c8df0117cc`. 지정 13개 패치를 순서대로 적용했다. 원본 SHA-256과 적용 stable patch ID 13/13이 일치했다. Windows GNU release locked/offline/jobs 1, 기존 단일 캐시와 정규 258 사본을 사용했다. 일반·격리 all-target 타입과 격리 앱 링크 각각 종료 0. 12개 표적은 모두 이 바이너리에서 등록되어 별도 라이브러리 링크는 필요하지 않았다.

| 범위 | 실제 exact 결과 |
| --- | --- |
| N029 | 2/2 통과 |
| G088 | 메뉴 왕복 1/1 통과, 교체 정의 거절 단위 시험 1건 종료 101 |
| R12, N043, N007, N016, N020, N022 | 각각 1/1 통과 |
| N019 | 1/1 통과. 실제 자식 1건 및 부모 1건 각각 통과 |
| N010 | 1/1 통과. 보호 2×2 사전 단언 및 양형식 송신 0 |

총 11/12 통과. 각 부모 exact는 한 건을 실행했다. G088 `preview::tests::master_position_recording_rejects_replaced_definition_in_both_formats`는 첫 형식 HWP에서 합성 파일을 작성한 후 `preview.open_file`에서 `Document(StaleVersion)`으로 실패했다. 최초 위치 `preview.rs:6462:47`. 교체 정의 승인·거절 단언과 다음 형식 HWPX에는 도달하지 않았다. 별도 G088 메뉴 왕복은 종료 0이었다.

N019 자식 stdout은 등록된 같은 FQN에서 실제 1건이 실행되고 통과했음을 보여준다. N010은 보호된 목적지를 포함한 2×2 선택과 날짜 채우기 가능 조건을 호출 전에 확인했고, HWP/HWPX 각각 `protected: blocked before transmission`에 도달했다. 로그는 기존 루프백 및 폐기 프로필 범위다.

정규 258 `bc7528ec27af3a28`의 매니페스트 SHA-256 `d7bc87b768f4564cd515e2c1bd19cb04301813a932e59514595370046a5a88f2`. 공식·폐기 사본 2,118개와 기존 증거 2,467개, 합성 시료의 전후 지문이 일치했다. 실제 표적명과 인수, 실행 수, 종료 코드와 stdout/stderr 지문을 포함한 117개 원시 기록을 `build/nr26/preserved-batch103`에 지문 대조 후 보관했다.

| 증거 | SHA-256 |
| --- | --- |
| 제품 아카이브 | `ab9a0fd778eaf4671dd85375ce96b3a0c2faff3459b56ab7e1aca0347d0d9b5f` |
| 후보 provenance | `479cc2cf8c826048775f6f0f4cd8b959e1af0a483d06a452d582050b9ea69fed` |
| 격리 EXE | `94da82839d662cc9140a147f99e4739fd37136d7adb4a122a6a82eeb686d3dc9` |
| 개별 결과 | `0b89c131cf4d8640d171447f0c35b935ee47f63859b513297bbaef3ebea03bf0` |
| G088 최초 stderr | `d2c72b443f7183bb9303b3f5ca2708ca4b7a0e3d861c6afe4e182682717228b0` |
| N019 stdout | `6d0f416ff0c449635f8d9160da051d94a6d31a774f555465bb5d01bf3f2fdf12` |
| N010 stdout | `7db67d214bb92ec3e24bddbfa1dd25a660cbeb73d926397b25ac6ff2d447e5d3` |
