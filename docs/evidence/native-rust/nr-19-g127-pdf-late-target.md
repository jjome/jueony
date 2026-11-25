# NR-07/19 G127 PDF 사본 저장 대상 충돌

기준 `a5accd6818c1192a895b07d2a7edf018080821b1`. 모아보기 저장 대화상자가 새 경로를 반환한 뒤에도 다른 프로세스가 해당 경로를 차지할 수 있다. 기존 PDF 작업은 이 충돌을 WinRT 래스터 생성과 PDF 압축을 끝낸 뒤에야 보고했다. 이제 작업자가 절대 PDF 경로의 기존 항목을 먼저 확인한다. 렌더 도중 생긴 파일은 기존 배타적 발행 경로가 계속 보호한다. 화면·메뉴, 페이지 배치, 쪽 선택 및 실제 인쇄 경로에는 변경이 없다.

회귀 시험 `print_preview::pdf_copy::compact_rgb_save_rejects_invalid_input_before_writing`에서 2쪽과 4쪽 각각에 대해 합성 PDF의 새 사본을 저장한다. 그 경로를 두고 손상된 입력으로 저장하면 입력 렌더 오류보다 기존 대상 충돌을 먼저 반환해야 한다. 기존 대상 및 원본 바이트 보존과 잘못된 입력에서 새 출력이 생기지 않는 것도 확인한다.

작업트리의 기존 Windows GNU 오프라인 캐시에서 실제 미리보기·PDF·래스터 소스를 포함한 경량 하네스를 링크했다. 필터는 전체 앱의 Windows 시험 실행 파일에서도 `--exact print_preview::pdf_copy::compact_rgb_save_rejects_invalid_input_before_writing --nocapture`로 재현한다. 경량 실행 파일과 원시 로그는 `build/g124/g127-publish-ui-harness.exe`와 `build/g124/g127-publish-test.log`에 있다. 정규 설치 GUI, 전체 앱 링크, 실물 프린터와 스풀러는 미실행이다.

표적 1개 통과(0.60초). 원시 로그 SHA-256 b17fd60183c3a63eb759b90f4e7fdb0505c9b9ac26b2a2b20ccf659a2c1a1489.
