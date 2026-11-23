# NR-13 · A045, A046, G057 기본 텍스트 바탕쪽

`section_master_text(section)`은 양쪽에 공통 적용되는 기본 텍스트 바탕쪽의 문구, 위치, 글자 크기, RGB 색과 굵게를 읽는다. `set_section_master_text(section, Some(&master))`는 생성 또는 수정하고 `None`은 삭제한다. 좌표 단위는 HWPUNIT이며 글자 크기는 1/100pt이다. 기존 텍스트 바탕쪽을 수정할 때 지정된 속성 외의 글자·문단 스타일을 이어받는다.

HWP와 HWPX 각 입력에서 생성 → 저장·재열기 → 수정 → 저장·재열기 → 삭제 → 저장·재열기를 확인했다. 여러 줄, 보조 평면 문자, 따옴표와 역슬래시를 포함한 문구 및 위치와 스타일이 재열기에 유지됐다. 변경된 쪽에서 문구와 굵게를 확인했고 뒤따르는 구역의 SVG가 유지됐다. [쪽 나누기 검증](nr-13-page-break.md)의 Windows GNU 직접 빌드 방식에서 `shared_master` 테스트가 통과했다. 로그는 `build/rhwp-wrap/nr-13-master-cache.log`에 있다.

홀짝 전용 및 복합 바탕쪽, 네이티브 편집기·Agent 연결과 독립 한글 비교는 후속 범위다.
