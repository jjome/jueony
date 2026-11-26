# NR-17 G106 왼쪽 캡션의 양수 표 오프셋

기준 `8af124660c35ed7529abc48a21741f1e6d49e7ce`. 기존 G105/G106은 일곱 줄 후속 본문, 뒤 표의 ±1000 HWPUNIT 및 위·아래·오른쪽 캡션의 저장을 검사했다. 이번에는 문단 2의 직접 통째 표에 폭 6000 HWPUNIT의 왼쪽 캡션을 배치했다. 초기 HWP 고정 시료를 시험용 모델로 복제한 뒤 HWP와 HWPX를 각각 구성했다. 원래 고정 시료 SHA-256은 `26eaf40bc2880304211af21fe66bb491885beb59b47c7c61952137d9f0cdcc88`이다.

공개 래퍼 `open_document` → 앞 본문 한 글자 편집 → `encode` → 재열기 → 같은 형식 재저장을 실행했다. 원본 입력 바이트, 앞 표의 프레임, 두 표의 셀 좌표·문구, 뒤 본문 줄과 텍스트 순서, 캡션 소유 주소 `(0, 2, 0)` 및 둘째 표와 캡션의 프레임 지문을 비교했다. 0 대조군을 +1000의 결과로 검증하면 오프셋 불일치로 거절한다. 이 거절은 시험의 지문 판정이며, 0 자체는 별도로 열 수 있는 정상 문서다. 양수 입력의 제품 저장은 기존 경로에서 통과해 제품 저장 차단 조건은 유지했다.

| 형식 | 뒤 표 Y, 0 대조군 | 뒤 표 Y, +1000 | 첫 저장·재열기·두 번째 저장 |
| --- | ---: | ---: | --- |
| HWP | 234.00 DIP | 247.33 DIP | 소유와 배치 동일 |
| HWPX | 242.00 DIP | 255.33 DIP | 소유와 배치 동일 |

Windows GNU 1.93.1의 18차 읽기 전용 Cargo 캐시를 사용했다. 18차 준비 매니페스트 source ID는 `ccf528d99a449241`, SHA-256은 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`이다. 체크아웃의 패치 257개 이름과 SHA-256을 대조했다. 18차 후보와 기준의 래퍼 소스, 패치, Prepare 스크립트가 일치했다. 기존 `librhwp.rlib`, `librhwp_wrap-45a7c1075fb5af75.rlib`, `libsha2-d0fb42c9ff683f8c.rlib`를 사용했다. 테스트 파일만 `rustc --test --target x86_64-pc-windows-gnu --edition 2021`과 링크 스레드 1개로 링크했다. 앱과 엔진은 다시 빌드하지 않았다.

```powershell
$exe = 'build/g106-positive-8af12466/overlap-tail.exe'
& $exe --exact g106_left_caption_positive_offset_round_trips_with_its_owner --test-threads=1 --nocapture
& $exe --exact captioned_multiline_tail_and_signed_second_table_offset_survive_hwp_encoding --test-threads=1 --nocapture
& $exe --exact n001_caption_direction_matrix_preserves_same_format_ownership --test-threads=1 --nocapture
```

세 표적 모두 종료 코드 0. 캐시 연결 명령은 로컬 `build/g106-positive-8af12466/check.ps1`에 있다. 같은 경로의 `exact.log` SHA-256은 `c57aab7df09052108e101e91d117d8cf10fdb715bb7b476565f98a987a3ec9ff`, 실행기 SHA-256은 `3a3690d11f7e2085cd485ac95d27788066ced268164105eb420d3f113e36f75b`다. 다단·분할 표, 새 제품 수준 오프셋 거절 정책, Shell 저장과 실제 한글 비교는 이번 표적 범위 밖이다.
