# NR-12 A006 Agent 연속 제목행 지정

통합 기준 `a8631bc8`. 기존 제목행 반복 메뉴 1661과 별도로 1693에서 수동 제목행 및 쪽 나눔 대화상자를 사용한다. 위에서부터 지정한 전체 행 수, 반복 여부와 쪽 나눔을 로컬에서 고정한다. 200셀 이하의 단순 본문 표만 다루며 반복에는 제목행과 본문 행을 각각 남기고 행 단위 나눔을 선택해야 한다.

같은 형식의 사본에서 기존 표 편집 포트를 실행하고 각 쪽 조각의 제목 셀이 페이지 안에 들어오며 본문 셀도 남는지 확인한다. 사본 저장·재열기 뒤 설정·배치와 함께 같은 검사를 수행한다. N045 승인 이후 모델에는 고정 지시와 단일 슬롯 0만 전송한다. 행 수, 반복 설정, 쪽 나눔 및 셀 주소는 전송하지 않는다. 별도 적용 승인 뒤에는 원본과 편집기·탭·선택·리비전·잠금을 다시 확인한다.

첫 Win32 검증에서는 편집용 셀 목록을 물리 배치 검사에 사용했다. 이 목록은 다음 쪽의 반복 표시 셀을 고의로 제외해 정상 제안을 전송 전에 거절했다. 배치 검사를 직접 소유 표의 렌더 트리 조각으로 이동해 잘리지 않은 제목 셀과 함께 놓인 본문 셀을 대조했다. 편집 셀 목록과 반복 표시의 선택 보호는 유지했다.

합성 12×2 표에는 처음에 제목행이 없으며 첫 두 행에 각각 라벨이 있다. Agent 메뉴에서 두 행을 지정하고 반복을 켠 뒤 같은 형식의 사본에 저장하고 재열어 첫 쪽과 이어지는 쪽의 제목·본문, 후속 본문과 이웃 표, Undo를 검사한다. 취소, 전체 행 반복 요청, 주입 응답, 늦은 잠금 및 탭 전환을 함께 대조한다.

```powershell
. ./build/rhwp-wrap/a031-a032/env.ps1
cargo test @common --no-run
```

Windows GNU 준비 엔진 `2d33cc40da36477e`와 오프라인 캐시를 사용한다. 생성된 테스트 바이너리에서 `native_openai_a006_assign_titles`와 `native_openai_a006_repeat_titles`를 각각 `--test-threads=1 --nocapture`로 비활성 데스크톱에서 실행한다. 실제 모델·한글 2024·복합 표는 이 검증 범위 밖이다.

기존 `2854bec2` 기준에서 빌드와 격리 Win32 두 표적 모두 종료 0. 새 지정 HWP·HWPX 각 8개 시나리오와 기존 반복 전환 HWP·HWPX의 켜기·끄기 각 9개 시나리오가 통과했다.

## 1693 통합 검증

`a8631bc85ec78ec5b1994eb3bbba8a9f5130e5a1`의 1682는 A014 글머리표에 속한다. 새 제목행 명령은 1693을 사용한다. HWND 검사에서 두 제목행 메뉴, 열 너비·행 높이, 구역 탭·단·용지, 번호·글머리표·저장 목록 명령의 ID와 Win32 메뉴 등록·메시지 매핑을 확인한다. 공용 창 충돌은 기준의 명령 분기를 유지하고 새 제목행 분기만 더하는 방식으로 해결했다.

- build/rhwp-wrap/a031-a032/a006-assign-final-build.log SHA-256 6e9398b50f2880979c49507c196b5f35397467d6cb4d4c9d23118e078003a98b
- build/rhwp-wrap/a031-a032/native_openai_a006_assign_titles-final.log SHA-256 4191f55e9a898be7a1bf92e5563cd7f76a4c514bd490340c8d217e4879ad0c24
- build/rhwp-wrap/a031-a032/native_openai_a006_repeat_titles-final.log SHA-256 4febf8320f08fefef04faa3131b98eb603cd1f0ea73ee2283b9c2d3cc83f1dc8

Windows 오프라인 빌드와 두 격리 Win32 표적 모두 종료 0. 새 1693의 명령 등록·다른 명령 ID 보존과 HWP/HWPX 삽입 설정, 저장·재열기, 반복 제목 렌더링, Undo와 거절을 재확인했다. 기존 1661의 두 형식 켜기·끄기도 같은 바이너리에서 통과했다. 구역·목록·행 높이·열 너비는 메뉴 등록 및 메시지 매핑까지 대조했다.

- build/rhwp-wrap/a031-a032/a006-1693-build.log SHA-256 9d990f52791c4fd51d76a64a3a84faa53bb91dfadf793212b857599a8be75419
- build/rhwp-wrap/a031-a032/native_openai_a006_assign_titles-1693.log SHA-256 e742b5daf999ba3321e019ef17488b547538fb158a4dc0488838c8cbacaeedbf
- build/rhwp-wrap/a031-a032/native_openai_a006_repeat_titles-1693.log SHA-256 019e3d584539ee9ca242bf74e09eb7adac2ad3c37a14527d7e6d8f6763421445
