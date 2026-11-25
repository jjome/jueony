# NR-12 A005/A006 기존 Agent 메뉴 재검증

기준 `f22534621edb802b40a236e85b5e717f4eff0d8e`. 합성 파일과 폐기 프로필, 실제 격리 Win32 Agent 메뉴와 localhost WinHTTP를 사용한다.

- A005는 일반 2×2 표에서 사각형 범위를 지정한다. 별도 편집 승인, 병합된 주 셀 주소, 네 문단과 후속 본문, 같은 형식 저장·재열기 및 단일 Undo를 검사한다.
- A006는 두 개의 연속 원본 제목 행과 행 단위 나눔이 설정된 12×2 표에서 기존 반복 전환을 사용한다. 반복 켜기와 끄기, Undo 상태를 각각 저장·재열어 첫 쪽의 원본 제목과 둘째 쪽의 제목 두 개·말단 본문을 확인한다.
- 두 경로 모두 전송 거절, 기관 정책 거절, 좌표 주입, 중복, 오래된 선택과 편집 취소에서 원본을 보존하는지 검사한다. A006는 동일 바이트의 파일 교체와 승인 뒤 탭 전환도 검사한다.

```powershell
. ./build/rhwp-wrap/a031-a032/env.ps1
cargo test @common --no-run
```

생성된 편집기 테스트 바이너리에서 `native_openai_a005_rectangle_merge`와 `native_openai_a006_repeat_titles`를 각각 `--test-threads=1 --nocapture`로 실행한다. 준비 엔진 `2d33cc40da36477e`, 기존 256패치와 오프라인 캐시를 재사용한다. 새 제목 행 지정이나 복합 표의 지원 범위를 확대하지 않는다.

Win32 표적 두 개 모두 종료 0. A005 HWP/HWPX 각 7개, A006 HWP/HWPX 및 켜기·끄기 각 9개가 통과했다. 제품 코드 변경, 외부 공급자 실행, 한글 2024 비교는 이 검증에 포함하지 않았다.

- build/rhwp-wrap/a031-a032/a005-a006-build-final.log SHA-256 6c2795c0538e7796dd1218299ff04db6cf3180040147bdc868e853aabbb5bca3
- build/rhwp-wrap/a031-a032/native_openai_a005_rectangle_merge.log SHA-256 0a632a2603766ef4bf59b95db2950c75c5b625d5d4dc1da81b1bc7d79f4d68bf
- build/rhwp-wrap/a031-a032/native_openai_a006_repeat_titles.log SHA-256 33ad1b0d1cc169f6ecbd73ce9e91d5617cda9a2710f52f063e2e90e952cd1408
