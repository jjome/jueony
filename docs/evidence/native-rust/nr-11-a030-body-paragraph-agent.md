# NR-11 A030 본문 문단 서식 Agent

기준 `f0ab185cf13f8a0f6dcfac68aff7e857bab4c735`. 제품 메뉴 `1686`에서 일반 본문 한 문단의 캐럿에 왼쪽·가운데·오른쪽 정렬 또는 문단 뒤 6pt를 지정한다. 여러 문단과 선택 범위 및 특수 영역은 거절한다. 기존 수동 정렬과 문단 뒤 6pt 포트를 사용한다.

문단 주소, 업무와 탭, 문서 리비전 및 변경 값은 로컬에 묶는다. 별도 전송 동의 뒤 고정 지시와 `set_body_paragraph_format` 슬롯 `0` 계약을 전송한다. 편집 승인에 문단 주소와 변경 전후 값을 표시한다. 실제 적용에는 기존 원본 및 입력 잠금 검사와 같은 형식 폐기 사본의 재열기 검사가 선행한다.

## 재현

- `pwsh -NoProfile -File build/a030-f0ab185c/build.ps1`은 Rust 1.93.1과 기존 오프라인 엔진 캐시를 사용해 현재 `rhwp-wrap` 소스와 Win32 합성 하니스를 빌드했다. 종료 0, 기존 소스 경고가 남아 있다.
- `pwsh -NoProfile -File build/a030-f0ab185c/test.ps1`은 별도 데스크톱과 폐기 프로필에서 `harness.exe --exact window::window_model_agent_test::window_agent_bookmark_test::body_paragraph_format_test::native_openai_a030_body_paragraph_format --ignored --nocapture --test-threads=1`을 실행했다. 종료 0, 표적 1개 통과. HWP·HWPX 각 14개 시나리오에서 네 옵션의 저장·재열기, 한 번 Undo, 원본 바이트, 직접 문자 속성 및 이웃 문단의 텍스트·정렬·간격을 대조했다. 입력·전송·편집 취소, 선택이 있는 상태, 다른 선택·디스크 원본, 승인 후 탭·업무 변경과 TSF 쓰기 잠금, 모델의 임의 정렬 인자를 거절했다.
- 최종 바이너리에 `--nocapture --test-threads=1 win32_menu_ids_match_only_genuine_menu_commands native_openai_a003_variable_length_menu`를 실행했다. 종료 0, 메뉴 ID와 기존 A003 2개 통과.

| `build/a030-f0ab185c` 로그 | SHA-256 |
| --- | --- |
| `build.log` | `d3e466a649030c39d560339ea6faf316a3843a08b5021a57f67b133c3a42a605` |
| `test.log` | `c2fbc21b3782173795eb6b9720495b461c79a76adea29b3c776a703d499958d6` |
| `regression.log` | `79e45977b596c625b3314c628c17e73718ee25f6497d72fbad1a2ce7faab1198` |

실제 공급자·설치판·한글 앱·전체 테스트는 미실행이다. 문단 서식 Agent의 범위는 위 네 옵션이다.
