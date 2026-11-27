# NR-26 72차 Windows 실행 근거

승인 코드 기준 `eefdc5c8914449d1b616feb48bb6cf0bbd1c03ca`, 최초 동결 `728076df52b9fbf9770de2268b2034b84550c457`. 최초 격리 전체 타입은 exit 101. `window_manual_macro_model_test.rs:533`의 `left_only` 및 `window_table_caption_test.rs:1348,1396`의 `root` 캡처에서 E0308 세 건이 발생했다. `build/nr26/batch72/type-isolated.log` SHA-256 `52347B2BE02A448EA8E5959C9393BB2AF24CA855FE84AD8AC15AE0337A0AD6CE`.

시험 콜백 보정 `a425d6cb96bcdc883d2f045c4a763c6967f9bbc7`는 const mode와 콜백 내부 폐기 경로 확인만 반영했다. 두 번째 격리 타입은 N038 시험의 `response` 문자열 추론 E0283으로 exit 101. `build/nr26/batch72-callback-fix/type-isolated.log` SHA-256 `D7AA836CA31F0244CE753D2E5EB6F4590BCC36BB65E31732EDBF1E99F5AAE96D`.

시험 문자열에 타입을 명시한 최종 실행 소스 `797e524a69371045fac98c18c776b93c77bfab4b`, 트리 `4fa77c35375d47e2545393774668a4e42ceac1ed`, 아카이브 SHA-256 `EC12CE44195FF83E36B78A97CCA8876EB34122235B1EABA61F8EA5F41E9A6F93`. 제품 동작과 기존 단언은 유지했다. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 71차 캐시의 분리 사본을 사용했다. 최종 격리·일반 전체 타입, 공식 래퍼, 격리 앱 단일 링크, 정규 파일·앱 및 OS runner는 모두 exit 0이었다.

| 실제 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 HWND 및 loopback | 18 | 0 |
| 공식 래퍼 | 1 | 0 |
| 일반 파일 및 앱 | 5 | 0 |
| 합계 | 24 | 0 |

- N011 HWPX 개요 머리 10개의 원시 왕복이 통과했다. N007 마지막 제목·제목 추가·첫 본문·첫 본문 삭제를 각 HWP/HWPX로 실행해 8건이 통과했다.
- N015 v13 콜드 재시작과 세 개체의 같은 프레임 클릭, v9–v12 재시작 대조가 통과했다. v13 로그에는 부모 1회와 게시 뒤 의도적으로 종료한 writer 시작 8회가 있다. 부모는 순서 3개와 첫 프레임 교체 대조 1개의 재시작 probe 각각에서 정상 종료와 단일 통과를 확인한다. writer는 별도 통과 건수에 넣지 않았다.
- N038 일반 파일 네 건과 격리 좌열·기존 편집/기록 동시 게시가 통과했다. 두 격리 표적은 각각 한 libtest 실행 기록을 남겼다.
- A038 역삭제 동의·재실행의 격리 부모와 자식은 각각 1건 통과했다. 평면 A038과 일반 strict 진단도 통과했다.

원시 `build/nr26/batch72-test-fix`. FQN·명령·실제 실행 수·exit·원시 파일 해시를 담은 `results.json` SHA-256 `A14DEBE2F6327FD9D4C2807DD6C6457995D6DD64A3A023CC602ABD6AA890A53E`. 격리 EXE `B2DD20521BCF8130D0711DA376F37401034BA62A5D77BBA6B1951602440BF621`. 격리 타입 `DD5847DD6CC8801E5EF3D62A63DCCCC7DDAE9F4E3196FFFE85E388C6C9EDB489`, 일반 타입 `30C75E118F4859EDAB000D3DB559F8CF58D9167196EDAAE07D213FF33FB49C26`. 시료 26개와 최초 실패를 포함한 보존 목록 3,058개의 전후 지문은 동일했다. 합성 자료·로컬 루프백만 사용했다.

작업 저장소의 `build/nr26/preserved-batch72-verification`에 검증 파일 168개를 지문을 대조해 보관했다. 최초 두 실패는 `build/nr26/preserved-batch72-first-type-check` 및 `build/nr26/preserved-batch72-second-type-check`에 각각 6개가 있다. 로컬 `main`의 HWPX 원시 개요 보존 `b7616bb8e`, N007 행 승인 경계 `3dfb9bd3f`, 왼쪽 열 매크로 `556af2160`, v13 보기 상태 `2e3b0d366`, A038 정규 메뉴 `c6303e4bf`의 제품·시험 코드는 실행 소스 `797e524a`와 일치한다.
