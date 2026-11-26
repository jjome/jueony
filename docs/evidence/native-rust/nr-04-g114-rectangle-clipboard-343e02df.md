# G114 HWP 단순 사각형 복사·붙이기

기준 `343e02df7b325be5007b9eabe871bef4e37c4814`. 선택한 한 쪽·단일 구역 HWP 본문의 독립 단색 사각형은 Ctrl+C와 기존 Copy 메뉴로 복사된다. 선택의 문서 리비전과 실제 도형 소유자를 대조하고, 바인딩된 원본의 파일 신원과 쓰기 정책을 확인한다. Ctrl+V와 기존 Paste 메뉴에서는 바인딩된 호환 HWP의 빈 일반 본문 문단만 지원하며, 동일 형식으로 대상 사본을 저장·재열기해 기존 래퍼 계약이 통과한 경우에만 한 편집으로 반영한다.

등록 이름은 `Jueony.PlainRectangle.v1`이다. 길이 접두사에 최대 1024바이트의 정규 JSON을 싣는다. 버전, 키, 범위, 배열, 유한 투영값과 정규 재인코딩을 확인한다. 로컬 문단 주소는 실리지 않는다. 모델 봉인은 인증에 사용하지 않고, 문서에 반영하기 전에 사본에서 복원한 모델의 지문과 다시 대조한다. 표와 사각형은 기존 등록형 전송·게시 확인 함수만 공유한다. HWPX는 사용 가능 범위를 늘리지 않았고 사각형 삭제는 연결하지 않았다.

`apps/editor-native/tests/fixtures/g114-plain-rectangle.hwp`는 고정 256패치 엔진 `2d33cc40da36477e`의 공개 API로 만든 합성 시료다. 빈 문서에 ‘원본 앞’과 ‘원본 뒤’를 입력하고 중간 빈 문단에 크기 9000×6000, 오프셋 (16000,22000), Square, rectangle 조건의 도형을 생성했다. borderColor 3154016, borderWidth 85, fillBgColor 11063392를 적용한 뒤 HWP adapter snapshot으로 저장했다. 시료 SHA-256은 `c9bd6e0f77e3a1e44b1e546e729e025cae189c6fe978e23aa0080e65e7345b26`이다.

`build/g114-rectangle-clipboard/build.ps1`의 오프라인 Windows 단일 잡과 `run-window.ps1`의 격리 데스크톱·폐기 프로필로 6개 표적이 통과했다.

- `native_g114_plain_rectangle_copies_and_pastes_only_into_hwp`는 양쪽 Copy/Paste 진입점, 게시 실패, 내용이 같은 파일의 물리 교체, 쓰기 보호, 잘못된 선택 대상, 비정규·초과 페이로드, HWPX 대상 거절, HWP 저장·재열기, 단일 Undo/Redo, 재열기한 도형의 편집 및 양쪽 원본을 확인했다.
- 사각형 삭제 거절, 구조 표, 일반 텍스트, PNG, 골라 붙이기 회귀 5개가 통과했다.

로그는 빌드 폴더의 window-build.log와 Rectangle, Boundary, Table, Text, PNG, PasteChoice의 각 run.log 및 exit.log다. OS 사용자 클립보드, 실제 사용자 파일·환경, 설치 키트는 시험하지 않았다.

추가 래퍼 표적 두 개도 0.47초에 종료 0이었다. 정규 조각의 재인코딩, 다른 버전·추가 키 거절 및 정규 형식으로 위조한 봉인의 사본 검증 실패를 확인했다. wrapper-test-run.log에 결과가 있다.
