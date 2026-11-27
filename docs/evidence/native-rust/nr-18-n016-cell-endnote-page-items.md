# NR-18 N016 공개 페이지 항목의 셀 미주 소유자

기존 7124207a 표지 조사에서 찾지 못한 경로를 공식 257의 공개 DocumentCore::dump_page_items_json에서 확인했다. 엔진의 rendering.rs는 이 조회를 기계 계약 JSON으로 문서화한다. fullParagraph 항목의 endnoteSource는 페이지네이션에서 직접 제공하는 원본 구역·문단·미주 컨트롤·미주 내부 문단·cellPath다. 가상 문단 번호는 렌더와 동일한 페이지 항목을 찾는 키로만 쓰며 순번 또는 표시값을 역산하지 않는다.

읽기 전용 rhwp-wrap 후보는 한 쪽, 직접 비병합 모델 셀과 단일 미주를 요구한다. 셀 소유 투영의 유일 프레임, 클릭한 유일 렌더 run, 일반 hit의 동일 쪽·구역·문단, fullParagraph의 유일 endnoteSource 및 요청 셀 경로를 대조한 뒤에만 현재 모델 값을 빌려준다. 중복 페이지 항목, 잘못된 이웃 셀, 원점 밖은 거절한다. 메뉴·저장 상태·편집·복원은 연결하지 않았다.

보강된 통합 표적 n016_page_items_bind_rendered_endnote_only_to_its_exact_cell은 합성 HWP/HWPX 저장·재열기 뒤 단일 셀 양성과 같은 값인 인접 두 셀 각각에 유일한 요청 주소만 일치함을 검사한다. 기존 렌더 태그 미노출 표적도 유지했다. Windows GNU Rust 1.93.1 구문 검사 4개와 git diff --check 통과. #17 슬롯과 겹치지 않도록 Cargo, 신규 링크, 타입 및 런타임 검증은 미실행이다. 기존 owner.exe가 증명한 것은 이전 일반 hit 응답까지다.

다음 확인은 54차에서 공식 257 JSON의 실제 fullParagraph와 cellPath 스키마, 보강 시험과 기존 표지 출력 실행이다. 값이 확인되면 명시적 조회 진입에 한해 쓰고, 선택 복원 연결 전에는 문서 지문·리비전·쪽 및 원본 교체를 HWND로 검증해야 한다.
