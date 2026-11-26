# NR-23/N038 중첩 표 위쪽 캡션 읽기 전용 비교

기준 `8db0b589362496b9eae97a7b0ee965a94c011db1`. [이전 기록 경계](nr-23-n038-nested-top-caption-recording-contract.md)의 첫 선행 포트다.

`rhwp_wrap::Document::nested_top_caption_evidence`는 현재 검증된 한 쪽 가운데 정렬 분할 런 위쪽 캡션에서만 비교값을 반환한다. 호출자는 문서 내부의 문단·부모 셀·중첩 표 소유 경로, 원문, 해석된 문단·글자 서식 지문, 캡션 폭·최대 폭·간격 및 각 정상 런의 위치·폭·높이·기준선을 받을 수 있다. 좌표는 페이지 좌표를 0.000001 DIP 단위 정수로 표현한다. 기존 직접 편집용 정규화로 위치와 폭을 지우기 전에 캡처하며, 기존 collector와 편집 비교 규칙은 동일하다.

서식 지문은 기존 본문 끝 붙여넣기의 해석 포트를 재사용한다. 글꼴·탭·테두리를 정의로 해석하고 문서별 서식 ID와 원시 보존 레코드를 지운 뒤 비교한다. 불안정한 엔진 ID·렌더 태그나 임의 JSON을 호출자에게 반환하지 않는다. 앱 저장·스키마·UI·원본 엔진 패치는 변경 범위에 포함하지 않았다.

## 실행

기존 256패치 오프라인 캐시를 사용했다. Windows GNU rustc 1.93.1, 가용 4,134,692 KiB와 경쟁 링크 0개에서 단일 스레드로 래퍼 테스트 하니스만 생성했다. 하니스 SHA256 `a434afcc26839fd4d81c5186bdb0ea0ada88fe3fdebd7434bc42f9a414f336c4`.

`editor-caption-evidence-tests.exe --exact rhwp::table_projection::paper_boundary_tests::nested_caption_public_edit_probe --test-threads=1 --nocapture` 결과 1개 통과, 0개 실패 (1.72초). HWP·HWPX 모두에서 소유 경로·원문 및 읽기 전후 바이트를 대조했다. 두 형식 모두 새 글자 서식 ID에 같은 정의를 넣으면 비교값이 같았고, 다시 저장해서 열어도 같았다. 같은 원문·경로의 글자색, 캡션 폭, 가로 원점 변경은 각각 다르게 비교됐다. 같은 표적에서 기존 끝 글자 편집·원복·재열기도 통과했다. 원시 로그는 `build/rhwp-wrap/nr23-g088-columns/n038-caption-evidence-test.log`다.

다른 형식으로 변환한 문서 간 지문 동등성, 새 업무 매크로의 저장·재생 및 앱 통합은 미검증이다.
