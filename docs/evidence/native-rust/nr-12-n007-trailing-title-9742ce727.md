# NR-12 N007 마지막 빈 반복 제목행의 원자적 삭제

기준 9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523과 88ea6a8d5의 양형식 거절·복원 대조를 사용했다. 공개 래퍼 delete_empty_last_title_row는 열린 HWP 또는 HWPX의 한 구역·한 쪽 일반 평면 표에서 반복 제목행이 둘 이상이고, 마지막 제목행의 모든 셀이 비어 있을 때만 한 행을 삭제한다. 일반 행 삭제 및 첫 제목행·첫 본문행 진입점과 메뉴 등록에는 변화가 없다.

기존 평면 표 유효성 검사로 병합·중첩·잠긴 표·보호 셀을 거절한다. 원시 높이가 바깥 높이와 다를 때는 기존 비례 배분이 모든 행에서 정수로 정확한 경우만 검토한다. 삭제 모델에서 바깥 높이는 삭제 행의 표시 높이만큼 줄고, 살아남는 원시 셀의 폭·높이·속성·내용 및 제목 상태가 일치해야 한다. 실제 조판에서도 표 시작 위치·폭, 살아남는 셀의 폭·높이와 정확한 y 이동을 확인한다. 원자 편집 안에서 HWP/HWPX를 같은 형식으로 다시 열어 표시·모델을 대조한다. 검사에 실패하면 변경을 확정하지 않는다.

## Windows 실행

기존 256패치 2d33cc40da36477e를 사용한 release-888b4e2b 의존 라이브러리를 읽기 전용으로 재사용했다. 준비 매니페스트 SHA-256은 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539로 릴리스 영수증과 일치했다. Cargo fingerprint에서 extern 파일을 확인하고 지문을 기록했다. Windows GNU Rust 1.93.1에서 래퍼 rlib와 래퍼 전용 시험 실행 파일만 직접 rustc로 빌드했다.

- build/n007-trailing-title/run.ps1 공개 래퍼 표적 3건 통과. 두 형식의 마지막 빈 제목행 제거, 제목·본문 원문과 여섯 셀 조판, 동일 형식 재열기, 체크포인트 원복·재적용, 잘못된 인덱스 및 내용 있는 제목행 거절, 앞선 첫 제목행과 일반 포트 대조.
- build/n007-trailing-title/run-unit.ps1 table_rows 표적 14건 통과. 새 시료에서 제목행 셋, 네 생존 행의 서로 다른 높이, 대상 및 생존 셀 보호 거절과 양형식 원본 바이트를 확인했다. 기존 제목행 삽입과 병합 보호 회귀도 포함했다.
- 초기 합성 표의 원시 행 높이는 각각 282 HWPUNIT이고 바깥 높이는 5128 HWPUNIT이었다. 여유 높이를 무조건 거절한 초기 진단을 보존했다. 정수 비례 배분에만 허용한 최종 경로에서 표시 높이 1282 HWPUNIT 한 행만 줄이는 것을 확인했다.

정규 앱/GUI 대형 링크, 메뉴·Agent 연결, 실제 사용자 문서 및 독립 한글은 미실행이다. 다쪽·복합 표와 나머지가 필요한 비례 배분은 지원 범위 밖이다.

| 원본 | SHA-256 |
| --- | --- |
| cache-inputs.json | 05f3cc060d3b56b02db1d5a416fb23b74e9fc64e0c8062cc9c1d2748abed8c53 |
| first.log | 0be3ef62302a7d6874f208101f55e2bbb7c9cb62b8dcd167da4923c93749cab5 |
| geometry-diagnostic.log | ec169c3092974cf7a1cf0ba27311a4589a903b895bb415528e5d1ea8b647f53c |
| height-diagnostic.log | c99aed5e56a14639da30ba2ea5cd3a7cfc4302023b80fb8f395af027eae16efe |
| last-title.exe | 6eb1ef073fbca8b188ce71d948157861820aca961e1668621c952e37f2b23b88 |
| librhwp_wrap.rlib | 03df5464956ce83ef1527ddd6df6577d01bf6677321c024fc22ce1230278f884 |
| link.log | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| run-unit.ps1 | 35f66cb17b9a93d45e2fdc898b1bb7ebb8f19edfe9e92e5863e9743e2a9fc1fe |
| run.log | 146dc60b9a034c426a882412851e58ebf2c40b665823a9239eee75d905ad0a78 |
| run.ps1 | a22f3d03dcc2c35d23eeacde438f5f1a374bae49fde8275a8ebf7c3a24097490 |
| table-rows-unit.exe | 7dfd1a969c09444af53c43c2560f748414b46894ceddb238ae78ac81c65185c4 |
| unit-link.log | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
| unit.log | 8d71c3b31d13a5f1efce2ccca9158fcc6a0cfec78dafeb924dfa8f3168346086 |
| wrapper.log | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |
