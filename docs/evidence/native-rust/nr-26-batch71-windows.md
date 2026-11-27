# NR-26 71차 Windows 실행 근거

승인 main `8ebaa5c5f17833cad27c9fa768597853f6855d37`, 최초 동결 `5199d98016a041781a83e315a48f2cae8e9e8f7a`. 최초 격리 전체 타입 exit 101. `render.rs:416`의 `painted_equations` 타입 추론 E0282. 원시 `build/nr26/batch71/type-isolated.log` SHA-256 `49443B9A1A5D5E2CE93937555DD01A11F440EF444AF81987DE3041293B0007BB`. 70차 빌드 캐시는 독립 사본으로 복사했다. 보정 실행 준비 중 캐시 재사용 스크립트의 경로 누락을 바로잡았으며 그 최초 Robocopy exit 16 로그도 보존했다. SHA-256 `63E8DB402526B5FE2D980D8742A4D7A7D8E5FD7C54138D8B6E09E110F0153645`.

`Vec<PaintedEquation>` 타입 명시 한 줄을 추가한 실행 소스 `b290c08072542769c66758125eac7e76c94cfe9a`, 트리 `86d0993dd8507d79c5ead5c35bb46c77d08882e3`, 아카이브 SHA-256 `3BE8C5F1FE6DBF91A29C02887B322D152FE02EB8DD4093F8C1390C5763F6AEB7`. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 격리·일반 전체 타입, 공식 래퍼, 격리 앱 한 번 링크, 일반 bin을 순차 실행했다. 모든 보정 타입·링크·OS runner exit 0.

| 실제 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 HWND 및 loopback | 8 | 0 |
| 공식 래퍼 | 2 | 0 |
| 일반 앱 bin | 1 | 0 |
| 합계 | 11 | 0 |

- N011 공식 래퍼 HWP/HWPX를 각각 1건 통과했다. 기존 NFC·다음 스타일 HWND도 통과했다.
- N007 일반 앱 strict exact의 A038 시험 전용 경계와 기존 평면 A038 HWND가 통과했다.
- N015 양형식 세 개체의 한 프레임·순서, 기존 v9 그림쌍, v10 수식, v11 혼합, v12 수식쌍 재시작이 통과했다.
- G011 합성 로컬 루프백에서 오래된 출처 거절 및 역할 분리가 통과했다. 기본 순차 런은 `--include-ignored`였고 같은 EXE로 `--exact --ignored` 1건을 별도 폐기 프로필에서 확인했다. 후속 대조는 위 11개 고유 exact 집계에 더하지 않았다. `g011-explicit-ignored/stdout.log` SHA-256 `23AD17538CF945AC6D0F363EC8E1D892E48F813A34BE503CB44F2B622D034341`.

원시 `build/nr26/batch71-type-fix`. FQN·명령·실제 실행 수·exit·지문의 `results.json` SHA-256 `362E980CA3EC3A3781F81CB7FFC819130678C0469C58D52D5D65E730F4E0A31A`. 격리 EXE `DDEB9B7E9E918116D2E7F6A19BF03A7F1F84EA943CBC13976882D17236BC4D9F`. 격리 타입 `A3BF4D00FC2283AB7BDBC1B43DC13EA7FDBAF1C40B0BF1F852A10D3DE078986E`, 일반 타입 `B58982D1BC513D867471CFFCE59DAA5DC13F4604FEC05EC4B859EED43909ECE4`. 시료 26개와 보호 ZIP·이전 로그 등 보존 목록 3,007개의 전후 지문이 일치했다. 운영 사용자 자료·원격·실제 계정은 사용하지 않았다.

작업 저장소의 `build/nr26/preserved-batch71-verification`에 로그와 검증 자료 120개, `build/nr26/preserved-batch71-first-type-check`에 최초 실패 근거 6개를 지문 대조 후 보관했다. 로컬 `main`에는 HWP 스타일 `200e8629b`, A038 시험 `ee42711d1`, 인용 응답 `3be6dd7f6`, 개체 선택 `830bd063f`를 반영했다. 반영한 제품과 시험 소스는 실행 소스 `b290c080`과 일치한다.
