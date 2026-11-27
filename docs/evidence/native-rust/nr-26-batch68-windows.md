# NR-26 68차 Windows 실행 근거

승인 main `862c3a2ef22d883c496009cc5468a1395b256bc0`. 앱 실행 소스 `7e8c746772a5b8aa9763398b2263b0c479031ac6`, 트리 `3ab8767a0c7c18d371cffd50ac65e9ecdfbb4355`, 아카이브 SHA-256 `27D2C83BE87E3EAFC76F0E5F683A7320EAF724A70BEAD8AF79575DA619C9282D`. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 격리·일반 전체 타입, 격리 앱 단일 링크와 기본 앱 bin은 exit 0.

최초 공식 래퍼는 `table_columns.rs:576`의 합성 `Paragraph` 구조체 갱신에서 E0451, 빌드 exit 101. 최초 로그 `build/nr26/batch68/wrapper-lib-build.stderr.log` SHA-256 `0631434642A114F9C8F9B759CDCBF829C968DE0EBB10BBA38F39D26A642F83D8`. 승인 보정 `f333495b9e92d39f8b8d61e497eae8a007548387`는 시험 시료 생성만 변경했다. 트리 `f19d3dc910e0ef6f2937bb620b204eb08185c3bd`, 아카이브 `281CE90BC9FF4BEEA3E03F4615C8BB830CC78F88697324B797538A6B84A5F099`. 원래 앱 슬롯 종료 뒤 보정 소스에서 래퍼만 빌드했다. 두 소스의 실행 증거를 분리했다.

| 실제 exact 부모 | 소스 | 통과 | 실패 |
| --- | --- | ---: | ---: |
| 격리 앱 | 7e8c7467 | 6 | 0 |
| 기본 앱 | 7e8c7467 | 1 | 0 |
| 공식 래퍼 | f333495b | 3 | 1 |
| 합계 | | 10 | 1 |

- N029 A4↔Letter, 방향, 네 여백과 기존 위 여백의 양형식 대조가 통과했다. N011 기존 NFC·다음 스타일 Win32와 N007 수동 메뉴 및 빈 꼬리 엄격 기본 앱 진단도 통과했다.
- 보정 래퍼에서 N007 숨은 주석 꼬리의 거절과 좁은 삽입·역삭제를 각각 `--exact --ignored` 한 건으로 통과했다. N011 기존 양형식 개요 수준 대조도 통과했다.
- N011 신규 일곱 수준 시험은 구역 개요 ID 단언을 통과했다. 기능 거절의 첫 HWP/HWPX 루프와 양쪽 바이트 불변을 지난 뒤, marker-free HWP 루프의 중복 이름 단언 `paragraph_alignment.rs:2806`에서 기대한 `InvalidRange` 대신 `UnsupportedContent`를 받아 exit 101. 이후 시작값 불일치 및 정상 가져오기·재열기, marker-free HWPX는 미도달이다. 로그 SHA-256 `4F98BADCEEAA5265063928C0F5CB9420F86F10C34583FB0746747FE31430ED70`.

앱 `build/nr26/batch68/results.json` SHA-256 `560E8EABE293C2C3204AAB75CD43B5049A2102A9990B76B34E425DB31719D559`, 격리 EXE `D3DE0F1635E938A75E19D9BF9E4F194E2C5514D4EF6DACA55C73F079F895BB7D`. 보정 래퍼 `build/nr26/batch68-wrapper-fix/results.json` SHA-256 `E47EC161D5933A89EB3E26F5E8A52AE72FC0F2A0EF0598CE73DDE94E6BCD0377`, 래퍼 EXE `E23A503433D8757636A30C4B2A0F8763941C7D82D816B5EBB9C61BDD9E80E0CB`. 시료 26개의 전후 지문 일치, 시료 목록 SHA-256 `B252D8225707D84EA45188C34AA9C8FFC73C5831A96BAB1566657A9261301327`. 최초 래퍼 로그와 앱 증거를 포함한 보존 목록 2,488개도 일치했다. 사용자 자료·외부 서비스·운영 설치는 사용하지 않았다.
