# NR-26 A030 평문 시료 교정 검수

**지정 1건 실패, HWP 옵션 10 도달 및 통과.** 고정 소스 `144ca6c56ec3116a84afea09164e893a3d6e40a3`, 트리 `0953e29414d8b70d2f5e2af867caff513234e69a`. `a2553df1`과의 차이는 A030 시험 파일 하나다. 공식 rhwp 257, Windows GNU release offline/locked/jobs 1. 변경을 포함한 격리 EXE 단일 링크 종료 0. Cargo `fresh=false` 및 새 절대 소스 경로를 확인했다. 전체 타입 검사는 이번에는 생략했다.

등록명 `window::window_model_agent_test::window_agent_bookmark_test::body_paragraph_format_test::native_openai_a030_body_paragraph_format`을 `--exact --ignored --test-threads=1 --nocapture`로 1건 실행했다. 84차 교정에서 막혔던 시료 준비를 통과했다. HWP에서 기존 사례와 옵션 10을 합해 `verified` 로그 40개가 남았다. 옵션 10 단색 배경은 승인·저장·재열기·Undo와 적용 취소, 오래된 대상, 위조 응답 및 유효하지 않은 색상 대조까지 진행했다.

옵션 11의 첫 HWP 정상 탭 사례는 메뉴 1686에서 동의 뒤 합성 루프백 요청을 수신했다. 적용이 거절됐고 `window_agent_body_paragraph_format_test.rs:344:25`에서 적용 수 0과 기대값 1의 불일치로 종료 101이었다. 결과 문구는 “이 본문 위치는 제안한 편집을 지원하지 않습니다.”였다. 옵션 11 저장·Undo와 후속 대조, 옵션 12, HWPX 실제 메뉴 루프는 미도달이다.

원시 경로 `build/nr26/batch84-a030-plain-fixture`. 합성 시료 62개와 이전 자료 557개 전후 지문 변경 0. 소스 tar SHA-256 `6011cf24575d60ed96f1962edefe03c41121e24da78d32687b94a9c91b74ddd6`, 격리 EXE `5032c33812062a22b3daae64683fbcf5ca0c395bd666320a2cc9fc6b75504646`, 결과 JSON `e26c5259ceee322e151fa644a985be36f469a0880892b09aba32c5825452498c`, 최초 stderr `34801f52579b84c503dde8561e251306e1771d43daa97a7f402c0621b304195c`.

작업 저장소 `build/nr26/preserved-batch84-a030-fixture`에 원시 파일 36개를 지문 대조 후 보관했다. 후속은 기존 혼합 HWP 거절 대조를 보존하고, 설정을 지원하는 별도 시료에서 왼쪽 탭을 검증한다. 세 메뉴 옵션의 시험 등록도 나눠 HWPX와 실선 테두리의 결과를 각각 얻는다.
