# G129 DOCX 텍스트 사본 · 26b3b61d 정규 키트

근거 기준 `55792f96`, 실행 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. 키트 CLI SHA-256 `f0a2df7d1b5f902cd3154684385a0fca2a70e1d7d8fdfadd5b8e4f3df255307b`, 매니페스트 `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00`.

저장소 합성 `word_fixture.rs`의 OPC 구성과 XML을 사용해 폐기 프로필에서 DOCX를 생성했다. CLI 시험과 같이 탭과 강제 줄바꿈을 제외했다. `review-docx`가 반환한 원본 SHA-256 `5320acbda04fd139f60f44fd0e36176fc5b312c44d423d56534818616667614e`는 디스크와 일치했다. 승인 지문 생략과 오답은 각각 종료 2와 1이었고 출력은 생성되지 않았다. 정확한 지문의 `import-docx --accept-text-loss`는 종료 0으로 새 HWPX를 생성했다.

`inspect` 재열기에서 1쪽 HWPX와 표 0개를 확인했다. 저장된 XML은 본문, 빈 문단, 표 셀의 텍스트를 원래 순서로 보존했다. 표 구조는 사전 검토에 표시된 대로 평탄화됐다. 같은 대상에 재시도하면 `TargetExists`로 종료 1이었다. 읽기 전용 원본과 이미 생성된 대상의 해시는 유지됐다.

원시 로그와 생성한 합성 파일은 `build/rhwp-wrap/validation-docx-26b3b61d`에 있다. 새 빌드, 외부 도구 및 네트워크는 사용하지 않았다.
