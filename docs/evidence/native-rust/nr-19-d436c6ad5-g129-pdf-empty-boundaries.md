# NR-19 G129 PDF 빈 쪽 경계

기준 d436c6ad571d77c339f51ce514f4b943c115e34b. 이전 NR-07 근거에서 실제 색 글리프의 가시 표현과 추출 좌표를 함께 보존하는 공개 포트는 확인되지 않았다. 같은 겹침 시험은 반복하지 않고 G129로 전환했다.

합성 PDF는 6쪽이며 1, 3, 4, 6쪽이 비어 있다. 2쪽과 5쪽에는 각각 Alpha Before, Omega After가 있다. 기존 8b7a9784 휴대용 CLI와 로컬 Poppler에서 review-pdf는 위 빈 쪽 번호와 6쪽을 보고했다. import-pdf --accept-text-loss는 승인 계획으로 새 HWPX만 썼다. 기존 CLI inspect로 6쪽을 확인하고, 재열기 XML에서 pageBreak 속성과 두 텍스트의 순서를 대조했다. 기존 대상으로 다시 저장하면 TargetExists로 거절했고 양쪽 바이트가 유지됐다.

원시 경로 build/g129-pdf-d436의 boundaries.pdf, copy.hwpx, run.log 및 existing.log를 사용한다. 원본 SHA-256 66d0955dca26834b45ae6a7c913e471093cc9762739e34e828ba6af7ad130082, HWPX dbfc837dff30ec5e9108dcc05d6bed2e4bf78d46db9b8756dcee10e2f3fa2049, run.log b2f51cbc2ffa0f3d246508e3310c78cb1be7fa53f701c4fd57cbfe90389e6799. CLI 명령은 review-pdf, import-pdf --accept-text-loss, inspect 순서다. JUEONY_PDFTOTEXT는 기존 로컬 pdftotext.exe의 절대 경로를 사용했다.

기존 제품에서 결함이 재현되지 않아 제품 로직은 유지했다. 앱의 page_boundaries_and_empty_pages_survive_reopening_without_clobbering 단위 시험의 한 개 중간 빈 쪽을 선두·연속·끝 빈 쪽 포함으로 보강했다. 이 Rust 시험은 재링크하지 않았다. 현재 수행한 검증은 위 기존 CLI 실검사다. 고정 엔진, 글꼴, 물리 프린터, 전체 링크는 건드리지 않았다.
