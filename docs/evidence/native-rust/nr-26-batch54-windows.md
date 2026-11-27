# NR-26 54차 Windows 실행 근거

기준 `f970732cf455f4dff9fda136402b41b08ee729aa`에 `090df56e6..34b328d9`에서 `1f47e6c1e`를, `34b328d9..5aa59ffe0`에서 `94f62cc0c`를 제외하고 지정 순서로 적용했다. 적용한 22개 stable patch ID가 원본과 모두 같다. `objects.rs`의 실제 기준 대비 변경은 `PageTextBox`의 `story_runs` 초기화 한 줄이며 기존 B079 캡션 시험을 유지했다. `patch-ids.json` SHA-256 `A002DDE5CB7534A3F2F1F9747BB31BDB0A941E077192B90DB7E8E50908DCA10B`, `objects.patch` SHA-256 `7244300BD180E75AA13465EB40B900F4C8729363CABD31A702E77B8753182E01`.

실행 소스 `31eb88e122f6b0bb961dc4913fd41cd9f5b47f3b`, 트리 `f7d9f855ee2ddd0a7666aacd067559b1cd7b1446`, 아카이브 SHA-256 `16DDCAAF84DD305AD678C5204805E020BBC0C6F5D36EF824010634F58AF4EBB9`. 공식 257 엔진 `ccf528d99a449241` 및 Windows GNU `--release --locked --offline --jobs 1`. 일반·격리 전체 타입과 앱 단일 링크 종료 코드 0. 격리 앱과 공식 래퍼는 각각 등록을 확인한 exact 하나씩 합성 파일·폐기 프로필에서 실행했다.

| 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 19 | 0 |
| 공식 래퍼 | 8 | 0 |
| 별도 N016 파일 시험 | 1 | 0 |

- G091 실제 HWP/HWPX 글상자 캐럿, F2의 ASCII 영문자·숫자 한 글자 입력과 다시 그리기, 늦은 보호, 동형식 재열기와 한 단계 Undo, 윤곽선·복구·일반 Ctrl+Enter가 통과했다. 래퍼 소유 런 대조도 통과했다.
- G113 실제 HWP 표 셀 포커스와 메뉴 거절, 보호·허용·재열기·Undo, 기존 HWPX와 양형식 대표 글꼴 대조, 공식 래퍼 5건이 통과했다.
- N011 실제 스타일 사본 가져오기는 정확히 게시한 스타일 ID를 골라 재열었다. 공식 래퍼 HWPX→HWP 리소스 증명도 통과했다. B079 기존 메뉴와 단계 시험 `--exact --ignored`, G038 두 리프 양형식, G099 역선택과 대체 거절이 통과했다.
- G035 혼합 형식·업무 재시작과 N044 게시 후 미확인 저장 재시작 부모를 모두 `--include-ignored`로 실행했다. 기존 강제 종료 대조, N032/R10 활동 기록 busy·동일 작업 재실행 차단 및 기존 읽기·요약 제어, R14 미래 보기 백업 v9 거절도 통과했다.

N016은 `7124207a`의 시험과 근거 두 파일만 올린 별도 소스 `b849dc783f82f85be26899d59f04ae8134787011`에서 실행했다. 아카이브 SHA-256 `240A606F9F9D1A97D0BE298E07F92416EFE6BE94EA66BB958820D1FE8BA4D14F`. 기존 공식 래퍼 캐시에서 `--test cell_endnote_owner`만 17.36초에 링크했고 `n016_direct_cell_endnote_roundtrip_lacks_public_render_owner` exact 한 건이 종료 0이다. HWP/HWPX 한 셀 및 인접 두 셀 시료 모두 가시 구조적 미주 표지 노드 배열이 비어 있었고, 일반 hit는 독립 미주 본문의 가상 문단만 반환했다. 이 시료는 셀 소유 공개 포트의 한계를 확인한다.

원시 경로 `build/nr26/batch54`. 정확 등록명, 실행 인수, 종료 코드와 로그 지문은 command JSON 및 결과 목록에 기록했다.

| 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | `78DADBD56B4EB71787C57F3E0CB594AFB68D0591EE804541C766AC549626A3A0` |
| optional-wrapper.exe | `E569B6ADD2A3DA42B43A28600E19568312B9E46318C54B2465D9599CDA9501DE` |
| app-results.json | `BE10B3E66B56FB3182D3E463BF652E55558D6EDD35C4FE8C62A03D5BA6C76CD4` |
| non-app-results.json | `FD5D07F6442F67858FF40F640B6B1208D57140841A2A986EF51400EB80CF1452` |
| n016-cell-endnote-owner.exe | `6FB9AF346319E46B7FFC4FF82634C89FA394A095D960B73F3C5DCFA2F4F54175` |
| n016.log | `C48B8E422682D8B52220DE158288EBEC12810E5CECDBA3EEAB3AEDB1AF258904` |

기존 e6d/a43/e2 ZIP과 53차 실패 원시 로그를 포함한 4,235개 경로 및 시료 60개의 전후 지문이 일치했다. 새 릴리스, 사용자 자료·설치, 실계정·외부 제공자, 한글 2024 및 물리 장치는 실행 범위 밖이다.
