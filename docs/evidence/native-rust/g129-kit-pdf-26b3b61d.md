# G129 디지털 PDF 사본 · 26b3b61d

근거 기준 `9c7e5a1a`, 실행 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 정규 키트 CLI SHA-256 `f0a2df7d1b5f902cd3154684385a0fca2a70e1d7d8fdfadd5b8e4f3df255307b`. 기존 합성 PDF `bc4818624c12f1a6bfdea877dae9a22b83d000fd0601fbb5c603ac02b5be97f0`, 로컬 Poppler `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`.

폐기 프로필에서 `review-pdf`가 2쪽과 계획 SHA-256 `d157e4474f946945a558df6b730f1e1ca2fdf46ac1f251200563ef1b3ed779be`를 반환했다. `import-pdf --accept-text-loss`는 잘못된 계획에서 종료 1, 출력 없음이었다. 정확한 계획에서 종료 0으로 새 HWPX를 저장했다. 재시도는 `TargetExists`로 종료 1이며 대상 지문이 유지됐다.

`inspect`로 HWPX 2쪽을 재열었다. 저장 XML에서 Alpha One·Beta Two와 Gamma Three·Delta Four의 한글 본문 및 둘째 쪽 시작 나누기를 확인했다. PDF 원본과 폐기 복사본, CLI 및 Poppler 지문이 전후 일치했다. OCR, GUI, 새 빌드, 외부 연결은 없었다. 원시 로그는 `build/rhwp-wrap/validation-pdf-cli-26b3b61d`에 있다.
