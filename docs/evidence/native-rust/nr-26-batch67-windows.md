# NR-26 67차 Windows 실행 근거

승인 main `840695051d4bd3c1dfc85f04b9475a5525f8599f`, 실행 동결 `a65abeab8ba55360f824f430d569b8ee8b842193`, 트리 `3398e4252f3204d3039abfeb2a36e24efe637ef8`, 아카이브 SHA-256 `0FB9977BE281F0F3E8E022538836722B2E48EDB6F2D645075805E7EEA079B6E3`. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 격리·일반 전체 타입, 공식 래퍼, 격리 앱 단일 링크, 기본 앱 lib 및 bin을 순차 실행했다. 타입 및 링크는 모두 exit 0. 소스 수정은 없었다.

| 실제 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 5 | 0 |
| 공식 래퍼 | 3 | 1 |
| 기본 앱 라이브러리 및 bin | 3 | 0 |
| 합계 | 11 | 1 |

- N029 첫 쪽 방향, 네 여백, 기존 위 여백이 통과했다. N015 v12 양형식 두 순서 재시작 대조와 N011 기존 NFC·다음 스타일 Win32도 통과했다.
- N011 `rhwp::paragraph_alignment::tests::n011_document_style_import_reuses_exact_marker_free_seven_level_outline`만 exit 101이었다. `paragraph_alignment.rs:2744` 첫 HWP 재열기의 구역 개요 번호 ID가 기대 2에서 1로 나왔다. 첫 스타일 가져오기 호출 전에 멈춰 새 일치 양성, 시작값 불일치·대상 결손과 불변 경계 및 HWPX는 확인되지 않았다. 기존 개요 수준 양형식 대조는 통과했다. 최초 원시 SHA-256 `6619D769BE938DC08D9D4B711C91148EEDE2198057B46475FEC5C0BAC77ED637`.
- N004 보정된 bound lib에서 재열기 뒤 혼합 형제 소유·조판과 한 개정·Undo/Redo·원본 단언을 통과했다. N007 빈 꼬리 엄격 시험과 공식 좁은 HWP 삽입·역삭제를 각각 `--exact --ignored`로 통과했다. 빈 꼬리 시험은 제품 준비의 보호 거절과 별개로 시험용 엄격 사전 검사 및 시험용 승인 후 저장·재열기, Undo/Redo와 바이트를 확인한다.
- N009 공식 래퍼 증거 생성과 같은 `JUEONY_N009_BOUND_SUM_PROOF`의 기본 lib 폐기 저장 진단을 각각 `--exact --ignored` 1건 실행했다. 기존 목적지·오래된 리비전 거절, 검증된 새 사본과 봉인 후보의 바이트 일치, 재열기 수식/조판과 원본 FileId 거절이 통과했다. 일반 사용자 쓰기는 검수 범위 밖이다.

원시 경로 `build/nr26/batch67`. FQN·명령·실제 건수·exit·로그 지문의 `results.json` SHA-256 `98E336D1D4AC201D9CFE08EDFBDFB3A1CF236552A1A14D50900670EDCF08E831`. 격리 EXE `F2FA246D0694345B9E5CA7A0E03C0EAE28C70D5621C11DDCE659824ADB5FBBEF`, 격리 타입 `FE7E8CEEF0D7E50420912A6E6E51DBDEE843E1E999B695AA27DFE228F886FF6E`, 일반 타입 `D8B55E79B5033ACFE230800808FA6071B42F7C57B0957CC69BAEA9408094857F`. 기존 폐기 시료 23개, N009 신규 3개 및 보존 목록 2,174개에 전후 차이가 없었다. N009 신규 목록 SHA-256 `7881E4F5CDCF150E40B806CB08D843E5DE3F9C7A57A6CCFCA6CBE2D1D3AADC5B`. 사용자 원본·외부 서비스·운영 설치를 사용하지 않았다.
