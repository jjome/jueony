# NR-23 구역 용지 기록 메뉴

업무의 반복 치환 목록에서 정의를 선택하고 구역 용지 기록을 누른다. 기존 용지 설정 창에서 변경한 값을 검토 창에 표시하고 승인하면 적용과 업무 기록 저장을 진행한다. 구역 기록 실행은 선택한 정의 이름으로 저장된 단일 구역 명령을 읽고 현재 구역과 변경 전 설정이 일치할 때 승인 창을 연다. 승인 취소 시 문서와 업무 기록을 그대로 둔다.

각 업무 정의 이름에는 기록 하나를 저장할 수 있다. 셀 기록과 구역 기록을 보관하려면 별도의 정의 이름을 사용한다. 편집과 기록 저장은 별도 단계이며 저장 실패 시 편집 결과를 알린다. 기록 스키마는 기존 버전을 사용한다.

Win32 후보는 64033d63 이후의 검색 및 탭 통합까지 포함하는 f71f6bae를 기준으로 한다. 구역 변경은 기존 용지 설정 표시 갱신을 공유한다. 별도의 저장 엔진이나 메뉴 ID를 추가하지 않는다.

검증은 `modal-tests.exe nr23_win32` 및 `latest-library-tests.exe nr23_`로 실행한다. 모달 검사에는 HWP/HWPX 각각의 목록 선택, 구역 승인·취소, 저장된 기록 재열기, 원본 보존, 결과 사본 재열기, 한 번의 Undo, 변경 전 설정이 달라진 재실행 거절이 포함된다.

셀 단독 후보 6396a1a4와 구역 포함 후보에서 Windows GNU 앱 실행 파일을 각각 빌드했다. 두 후보에서 모달 표적 1개와 라이브러리 표적 5개가 각각 통과했다. 셀 단독 로그는 `build/rhwp-wrap/nr23-cell-snapshot/build/rhwp-wrap/nr23-f71/verification.log`에, 구역 포함 로그는 `build/rhwp-wrap/nr23-f71-section/verification.log`에 있다. 모달 검사는 실제 목록과 승인 창을 구동하고 용지 설정 값은 편집기 포트로 공급한다.

## af6a8b3a 통합 확인

OpenAI 도구 승인과 PDF 인용을 포함하는 af6a8b3a에 후보를 적용했다. 기준 커밋의 메뉴 ID, 모델 런타임, PDF 승인 코드와 입력 범위를 유지했다. 실행 파일은 Windows GNU 캐시로 빌드했다.

- `modal-tests.exe nr23_win32` 1개 통과. HWP와 HWPX 각각에서 파일 연결이 없는 셀 문서의 취소, 승인 후 첫 저장 및 재열기, 한 번의 Undo를 확인했다. 구역 기록의 작성자 문서도 파일 없이 시작했다.
- `latest-library-tests.exe nr23_` 5개, `macro_` 13개 통과. 기존 사용자 치환 정의와 기록 스키마, 다른 기하 거절, 원본 보존을 검사했다. junction 권한 검사 1개는 건너뛰었다.
- `modal-tests.exe <필터> --include-ignored --test-threads=1`에서 `win32_menu_ids`, `native_model_agent_menu_integration`, `native_openai_rewrite_wire_integration`, `native_pdf_chat_model_dispatch`가 각각 통과했다. 격리 Win32 데스크톱 권한을 받은 재실행에서 로컬 합성 OpenAI와 PDF 입력을 사용했다.

로그는 `build/rhwp-wrap/nr23-af6-verified`의 `verification.log`, `macro-regression.log`, `neighbors.log`에 있다. 이웃 검사 로그는 최초 샌드박스 접근 거부와 권한을 받은 재실행 결과를 함께 기록한다.
