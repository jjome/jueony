# 26b3b61d 오프라인 키트 MCP HWP 사본

근거 기준 `e0de74efeb64f5c95f4a221544d8fdb9310d95a5`, 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 키트 CLI SHA-256 `f0a2df7d1b5f902cd3154684385a0fca2a70e1d7d8fdfadd5b8e4f3df255307b`, package.json SHA-256 `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00`.

기존 G127 합성 HWP 한 개를 새 폐기 루트로 복사했다. 원본 SHA-256과 0번 구역 0번 문단의 정확한 기대값 `G127 PAGE 1 XXXX`를 이전 HWPX 시험의 stdio 요청 형식에 넣었다. 로컬 초기화 및 단일 도구 열거 후 기존 대상은 거절됐다. 해당 자식 프로세스의 Windows 승인 버튼을 누른 뒤 새 `copy.hwp`가 저장됐고 응답의 SHA-256 `36963a73a79cc8cb8544f22014ed96c7278c60b33b59ff99979f9f25d81b74c5`이 실제 파일과 일치했다. 같은 CLI의 inspect로 HWP를 다시 열었다. inspect가 문단 본문을 반환하지 않아 재열기 후 교체 문구는 별도 추출하지 않았다. stdio 종료 0.

원본, 기존 대상, 키트 CLI 및 package.json 해시는 전후 일치했다. 기존 HWPX 스크래치의 요청을 읽기만 했다. 새 빌드, 사용자 설정 변경, 외부 요청은 없었다. 원시 요청·응답·재열기 및 지문은 `build/rhwp-wrap/validation-mcp-hwp-26b3b61d`에 있다.
