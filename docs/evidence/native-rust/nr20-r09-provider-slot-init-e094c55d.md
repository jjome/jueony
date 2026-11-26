# NR-20 R09 저장 제공자 슬롯 초기화

기준 `e094c55d57ad6643d74cd9aef25e6e8ef1c220c4`. 제품 `load_saved_key`는 호출된 제공자의 슬롯만 연다. 프로필이 비어 있으면 디렉터리를 만들지 않는다. 이전 최종 디렉터리 핸들 보호는 이 기준에 포함돼 있다.

폐기 프로필에 네 제공자 슬롯을 한 번 시드하고 Gemini 슬롯만 손상시켰다. 이후 초기화는 재등록 없이 OpenAI·Claude·HyperCLOVA X를 읽고 Gemini만 오류를 반환했다. 읽어온 HCX 키로 WinHTTP 요청을 승인된 합성 endpoint에 보내 정상 텍스트를 받았다. 모든 슬롯의 파일 바이트를 전후 대조했다. 제품 결함이 확인되지 않아 검증 소스와 근거만 추가했다.

전용 Windows worktree에서 `New-Item -ItemType Directory -Force build/nr20-slot-init-e094c55d/profile` 다음 [소형 빌드 스크립트](nr20-provider-slot-init-probe.ps1)를 실행한다. 스크립트는 기존 Windows GNU 캐시와 제품 저장소·WinHTTP·제공자 모듈을 사용한다. `load_saved_key`의 실제 소스와 프로필의 자격증명 경로를 가져오며, 무관한 업무 복구 메서드는 하니스에서 제외한다. `TEMP`, `TMP`, `APPDATA`, `LOCALAPPDATA`를 폐기 폴더로 설정한다.

- `build/nr20-slot-init-e094c55d/g131.exe --ignored --test-threads=1` 종료 0, 초기화 1건과 기존 G131 2건 통과. `test.log` SHA-256 `9adcf3c7b054076983da10469e55c9196dfb5e98a2b0878b23686bb5889d473b`.
- 같은 바이너리의 `model_credentials::tests --test-threads=1` 종료 0, DPAPI 9건 통과. `dpapi.log` SHA-256 `bdce9b8c4fde71136597ff3412ec09c36f5e5c71145076fe79cb9cdabb924623`.

실제 계정·자격증명, 외부망 및 GUI 링크는 미실행이다. WinHTTP 전송 검증은 HCX localhost에 한정된다.
