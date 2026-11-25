# NR-22 등록 XLSX의 참고 자료 선택 및 인용 검토 진입

기준 `e6cf0c9a488828e9473eb08ef576c685b101b69a`와 Excel 포트 `f1888045f849bdc5fbedd1d75b4686e32d3a28a7`. 기존 참고 자료 선택 창의 연결 파일 목록에서 현재 업무의 XLSX를 표시하고, 선택한 한 파일을 기존 Office 인용 검색에 전달한다. 결과에는 사용자 표시명과 시트·셀 주소를 표시한다. 선택한 셀의 발췌를 다시 검증하고 기존 `SelectedReference::Excel` 인용 검토 경로로 넘긴다. 검색이나 선택에서 모델을 호출하지 않으며 최종 승인은 기존 경로에서 원본을 다시 검증한다.

확인에는 Windows GNU Rust 1.93.1과 로컬 의존성을 사용했다. 네이티브 라이브러리를 빌드하고 현재 편집기 전체 `main.rs --test --emit=metadata` 검사를 통과했다. `build/nr22-xlsx-exec/editor-result.log` SHA-256 `d7b7e5e85c1341c8fd2d4397a7717140addd0df3d8ac937f8570ad67aba35ca1`. 추출·값·좌표·승인 회귀의 실제 Windows 실행은 별도 기록이다. [포트 실행 결과](nr-22-linked-xlsx-port-38e2.md)

제품 선택 창의 실제 클릭 검수는 미실행이다. 이 경로는 셀 발췌와 인용 검토를 제공한다. 등록 XLSX의 별도 원본 확인 버튼 연결은 후속 범위다.
