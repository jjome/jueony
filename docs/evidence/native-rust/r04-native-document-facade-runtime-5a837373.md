# R04 · 외부 네이티브 문서 소비자 실행

기준 5a83737357cb2321d1d244e2d3cce99c6e17dd71. 기존 R02/R04 공개 타입·비공개 핸들 검사에 외부 Windows GNU 소비자 실행을 추가했다. 소비자 소스는 r04-document-facade-runtime-probe.rs이며 앱 공개 크레이트와 표준 라이브러리만 가져온다.

18차 Cargo 영수증의 libjueony_editor_native-acff92e872db01f0.rlib를 읽기 전용으로 링크했다. SHA-256 84db1d336b897b0a09b0c2e418ae37835c651dc591a25dd50f2cb340da72b5b0. 기준의 apps/editor-native와 engine/rhwp-wrap/src는 18차 제품 스냅샷과 git diff --no-index --quiet 종료 0으로 대조했다. 공식 준비 source ID ccf528d99a449241, 257패치, 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390. Rust 1.93.1 Windows GNU, 외부 소비자 하나만 링크했으며 정규 GUI나 엔진 재빌드는 없다.

HWP·HWPX 각각 1건 실행, 종료 0. 파일 열기, 1쪽 본문 및 배치, 같은 형식 재인코딩·바이트 재열기와 동일 배치, 빈 입력 InvalidDocument, 미지원 입력 Unsupported, 확장자 불일치 FormatMismatch, 쪽 범위 InvalidPageRange를 확인했다. 편집한 같은 문서의 이전 개정은 조회와 재인코딩에서 StaleVersion으로 거절됐다. 별도 재열기 문서의 개정, Undo 후 배치, 원본과 확장자 불일치 사본 전체 바이트를 보존했다.

재현 build/r04-facade-runtime/run.ps1. 원시 로그 run.log SHA-256 f8e3af15730d2a91aea325ce947639692aab9ba5cf63d5ba87931b93134e6aba, 실행기 facade.exe SHA-256 63755b445870bcd4419b111b6868fc37b3a976a86ee4a189e625ed82e3bd04c7. 이번에 선정한 공개 파일·바이트 열기, 페이지 조회, 인코딩, 오류·개정·원본 계약은 충족한다. R04 전체의 AI 46종 handler, 모든 수동 이력 및 target/충돌/부분 실패 적합성은 이 표적 범위 밖이다. 제품 코드 변경은 없다.
