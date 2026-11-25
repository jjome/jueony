# NR-12 A050 병합 주 셀 지정 문단 교체

기준 `dd6ee66b2d2875648951a84c5da03f89b3f2cdf4`. 실제 메뉴 1615에서 가로 병합 주 셀의 두 번째 문단 전체 `둘째`를 로컬로 지정한다. 합성 WinHTTP가 `새말`을 제안하고 승인창에는 정확한 셀·문단과 UTF-8 범위 0–6을 표시한다. 인접 첫 문단과 이웃 셀, 병합·일반 셀의 주소·치수, 렌더 서식을 대조한다. 교체한 런의 텍스트와 글자 폭만 비교에서 보정한다. Undo 상태에서는 동일 형식 새 사본을 재열어 원래 모델과 배치를 확인한다.

기관 정책·임의 문단 주소 주입·편집 승인 취소·승인 뒤 다른 셀 선택·늦은 파일 잠금이 원본 및 개정을 보존하는지 두 형식에서 비교한다. 한 글자 경로는 별도 기존 표적으로 실행한다.

```powershell
. ./build/rhwp-wrap/a031-a032/env.ps1
cargo test @common --no-run
```

생성된 Windows GNU 편집기 테스트 바이너리에서 `native_openai_replace_primary_release_menu` 및 `native_openai_a050_single_character_menu`를 각각 `--ignored --test-threads=1 --nocapture`로 격리 데스크톱에서 실행한다. 준비 엔진 `2d33cc40da36477e`, 합성 프로필·키와 localhost만 사용한다. 다른 길이의 교체, 복합 격자, 외부 공급자 및 한글 2024 비교는 이 증거의 범위에 포함하지 않는다.

오프라인 Windows 빌드와 두 Win32 표적 모두 종료 0. 각 형식에서 지정 문단 6개 및 기존 한 글자 6개 시나리오가 통과했다. 제품 소스는 그대로 두고 회귀와 근거만 추가했다.

- build/rhwp-wrap/a031-a032/a050-paragraph-build.log SHA-256 1ee21339b7a0b1a328346aa98887c8ee5293bd9320e9c8454c3eb6532a9f95a1
- build/rhwp-wrap/a031-a032/native_openai_replace_primary_release_menu-dd6.log SHA-256 ef5fa66c29690bdb90dd2b68301105ece261ac55655c59884d97a4a472dede38
- build/rhwp-wrap/a031-a032/native_openai_a050_single_character_menu-dd6.log SHA-256 01c0d723a9db785c1a3a42e20af670985b9dcf70e5ee4385edc63cba24d8d551
