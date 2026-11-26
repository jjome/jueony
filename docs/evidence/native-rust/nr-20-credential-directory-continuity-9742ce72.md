# NR-20 N024/G131 활성 자격증명 저장소 범위

기준 `9742ce727d5e4d9b1bddaf76f2a86d8f37e3b523`. G131의 기존 WinHTTP 표적은 승인한 localhost 목적지, 교차 목적지 요청 및 리디렉션, 도구 미지원 모델을 검사한다. 독립 실패 경로는 DPAPI 저장소의 디렉터리 수명에 있었다. 기존 `CredentialStore::open`은 reparse point를 걸러낸 뒤 정규 경로만 보관했다. 합성 저장소를 열고 제공자 슬롯을 기록한 다음에도 폴더 이동이 가능했다. 같은 경로에 별도 디렉터리를 만들면 경로를 다시 여는 후속 슬롯 연산의 대상이 달라질 수 있었다.

Windows에서 저장소가 열려 있는 동안 최종 디렉터리 핸들을 삭제 공유 없이 유지한다. 디렉터리와 reparse 속성은 그 핸들에서 확인한다. 기존 DPAPI 제공자별 슬롯과 엔트로피를 재사용한다. 변경 범위는 활성 저장소의 최종 디렉터리이며 상위 경로 잠금이나 다른 Windows 사용자 인증을 보장하지 않는다.

## 실행 근거

- `build/nr20-endpoint-scope-9742ce72/baseline.ps1`은 기준 제품 모듈에 신규 테스트만 붙여 링크했다. `baseline-tests.exe active_store_keeps_slots_in_the_opened_directory --test-threads=1`이 예상대로 종료 101이었다. 열려 있는 디렉터리의 이름 변경이 성공했다. `baseline-test.log` SHA-256 `c57f1f23c200b872c5aa0cd2c98432b0f22c40a510ab7a2336c9902c5685d8ef`.
- `credentials.ps1`은 현재 제품 `model_credentials.rs`를 기존 Windows GNU 로컬 캐시로 링크했다. `credential-tests.exe --test-threads=1` 종료 0, 10개 통과. 활성 저장소는 이동을 막고 원래 Claude 슬롯을 읽으며 OpenAI 슬롯을 비워 둔다. 닫은 뒤 별도 경로에 새 디렉터리가 만들어져도 이전 슬롯이 섞이지 않았다. 기존 슬롯 교차 복호화·무결성·재실행도 통과했다. `credential-test.log` SHA-256 `3597b687b3fb7d465a12a40a1c39dde924d9c6009581e9c5ea79f213c4fb49e5`.
- `g131.ps1`은 기존 제공자·WinHTTP 모듈의 소형 표적을 링크했다. `g131.exe --ignored --test-threads=1` 종료 0, 승인 출처와 HCX 미지원 모델 2개 통과. `g131-test.log` SHA-256 `f2ae09dd00afb76322ed2042e4a69e27041983c25d109f92b596c3c2e5295b4a`.

준비 엔진 매니페스트 `2d33cc40da36477e`의 256패치를 확인했다. 소형 표적은 엔진 또는 GUI를 새로 링크하지 않았다. 합성 키, 폐기 프로필 및 localhost만 사용했다. 실제 OAuth 등록·동의 및 계정, 외부 요청, 전체 GUI는 미실행이다.
