# NR-26 18차 257패치 Windows 통합 검수

고정 로컬 main 9a43f6d253f793d3204b8a73559244b86a5459cf 위에 57ab0c677, 506536ecf, 2cffb4317을 순서대로 적용했다. 마지막 적용의 충돌은 보호 미리보기 근거 문서 한 곳이었고 양쪽의 래퍼·메타데이터·HWND 시험 준비 기록을 보존했다. 제품·시험 코드는 자동 병합됐다. 고정 후보 0c2f5cfb0922c3a7605883094890e9b90c473b91, 트리 6f24bcc76556889747d0f35d8f17647e4e7886d1이다. git diff --check를 통과했다.

전용 경로 build/nr26/batch18의 product.tar SHA-256은 eb6e554967cd12226d8fc07146087155beaa8856871a4262439b7897d249e3ea다. 제품 공식 257패치 rhwp source ID ccf528d99a449241, 고정 upstream 1a76570e833917d15817415a53c09ad61ab3203f와 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 확인했다. 15차 대비 엔진 패치·공식 Prepare 스크립트·Cargo.lock이 일치한다. 17차 G039 시험 드라이버의 바이트가 같다.

MenuCommand의 명시값과 자동 증가값을 대조한 결과 294개 중복 0개다. G039는 17차의 합성 source.hwp 및 source.hwpx만 읽기 전용으로 복사해 JUEONY_G039_SYNTHETIC_FIXTURES에 지정한다. SHA-256은 각각 921a959e5bd9816eed80c67f18c8316c32f3001bd5f0eeea303511dfab13573c, 047f0039f89e5cd048cb9896517b527ab828d4186dcf2f068275f25edc8d2ca0이다.
