# 26b3b61d 오프라인 키트 MCP stdio

근거 기준 `a71cf851`, 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 키트의 `package.json` SHA-256은 `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00`, `jueony-doc.exe`는 `f0a2df7d1b5f902cd3154684385a0fca2a70e1d7d8fdfadd5b8e4f3df255307b`였다.

폐기 문서 루트에서 합성 G127 HWPX 한 개를 복사했다. `jueony-doc mcp <absolute-document-root>`가 초기화 `2025-11-25`와 초기화 알림 뒤 단일 도구 `jueony_save_edited_copy`를 반환했다. 실제 원본 SHA-256 및 정확한 0번 구역 0번 문단 `G127 PAGE 1 XXXX`를 전달했다. 기존 대상은 `Target must be a new path.`로 거절됐다. 합성 요청만 CLI 자식 PID의 네이티브 승인 버튼으로 승인했으며, 새 `copy.hwpx`만 저장됐다. 응답의 출력 SHA-256이 파일과 일치했고 CLI inspect로 다시 열었으며 첫 문단이 `MCP approved synthetic paragraph`임을 확인했다. 원본과 기존 대상 지문은 유지됐다. EOF에서 종료 0이었다.

요청·응답·재열기 결과·지문은 `build/rhwp-wrap/validation-mcp-26b3b61d`에 있다. 사용자 설치를 변경하거나 새 제품을 빌드하지 않았다. stdio 자식에 실제 키를 전달하지 않았고 외부 서비스 및 네트워크를 사용하지 않았다.
