# NR-12 N007 HWP 본문 런과 원시 줄 입력 진단

기준 `8e3bc564644bf500f40a4ae682edd514be572a1e`. 실측된 61차 앱 재열기 차이는 ‘표 뒤😀’의 y와 베이스라인 각각 1 ULP였다. 합성 승인 시험과 같은 `narrow-table.hwpx`를 사용한다. ZIP XML에서 구역 0의 본문 문단 0은 ‘표 앞’, 1은 표 앵커, 2는 ‘표 뒤😀’임을 확인했다. 문단 2에는 HWPX 입력의 저장 lineSeg가 없었다. HWP 저장·재열기 시점의 원시 줄 데이터를 별도로 측정해야 한다.

새 시험은 HWP 원본을 열고 공식 래퍼로 병합 옆 열을 삽입한다. 원본, 편집 직후, 저장 사본 재열기의 세 단계에서 런의 구역·문단·문자 위치와 렌더 부모 계층을 확인한다. 표나 머리말·꼬리말 소유가 섞이면 실패한다. 본문 줄의 정수 `line_segs`, 표 전 문단과 앵커의 줄 입력, 표 트랙과 원시 CTRL_HEADER, 페이지·부모·런의 위치와 지역·절대 기준선을 출력한다.

별도 HWP CFB 읽기는 같은 본문 문단의 `HWPTAG_PARA_LINE_SEG` 레코드를 원본·저장본·재열기 후 무편집 사본에서 직접 추출한다. 원시 레코드 바이트와 편집 직후·재열기 모델이 각각 일치하는지 기록한다. 일치 여부는 미리 가정하지 않는다. 페이지 비교나 Agent 소유 처리는 변경하지 않았다.

ZIP XML 확인과 `git diff --check`를 수행했다. Cargo·링크·시험·HWND는 실행하지 않았다. 실행 후 같은 정수 좌표와 소유, 같은 표·부모 입력이 확인되기 전에는 저장 비교의 정규화 근거로 사용하지 않는다.

```powershell
& $wrapperTests --exact rhwp::table_columns::tests::n007_hwp_disjoint_column_trailing_body_lineseg_evidence --ignored --nocapture --test-threads=1
```
