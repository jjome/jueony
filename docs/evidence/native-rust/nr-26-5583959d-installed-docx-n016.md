# 5583959d 정규 설치 DOCX와 N016 검수

점검 main `03ccd621be97bf889aa6aad6d71ce1813e1640e7`, 제품 `5583959d36f2cd6f9d95b509210d962016ca5e5a`, 엔진 `2d33cc40da36477e` 256패치. 작업 01 공식 키트의 패키지 SHA-256 `38b082a8753a0631bb33b67429f8d095fd6df46078e65e5ac7163ccfd3838ea2`, GUI `8a431355e073372b0667f3fa60d358d5c332cccc45d6fd9114eb928a0b46a858`, 문서 CLI `48b011480670b8567cf878c1275d8d068c9efbb9da59b474e7149114442bf190`. 제품 아카이브 SHA-256은 `50a2a2fbb5913840d697a317b482a49016668aa76437684225cbd4bbe307fa47`이다. 검사·빌드·패키지 종료 0과 설치 패키지 검증을 확인했다.

[준비 커밋의 명령·시료](nr-26-5583959d-install-probe-preparation.md)를 그대로 재사용했다.

- **DOCX 통과.** `review-docx`의 원본 SHA로 가져오고 별도 설치 CLI 프로세스에서 `inspect`를 실행했다. HWPX 한 쪽, 표 하나, 셀 네 개를 확인했다. 섹션 XML은 ‘앞 합성 문단’ → 2×2 표(`가😀`, 빈 셀, `third`, `fourth`) → ‘뒤 합성 문단’ 순서였다. 틀린 SHA는 출력 없이 거절됐고 기존 출력은 `TargetExists`로 거절됐다. 원본 해시와 사본 해시 `8b1a3379cba9315cef1697283f271b72379a0aa803712df72de1a0da305855ac`가 유지됐다. 이번에는 양쪽 문단이 있는 한 배치만 실행했다.
- **N016 오류 안내 통과, 선택 복원 실패.** HWP·HWPX에서 편집기 소유 읽기 전용 창과 `가😀나`의 역방향 선택 `3→0`을 확인했다. 첫 닫기 뒤 두 상태줄에 ‘누름틀 선택 위치를 저장할 수 없습니다.’가 표시됐다. 새 프로세스에서는 `[1,1]`로 열렸고 자동 게시 레코드는 생성되지 않았다. 형식별 최초·재열기 프로세스 모두 `save: publish kind=PermissionDenied os=Some(5)`를 남겼다. `load` 오류는 없었다. 두 원본 지문은 준비한 이전 시료와 일치했으며 네 편집기는 종료 0, 복원 단언을 포함한 검수기는 종료 1이었다.

로그는 `build/task17/5583959d/` 아래에 있다.

| 파일 | SHA-256 |
| --- | --- |
| `docx.log` | `491f9f89bc7952a5c776da8b459b102e8baf1f2808ec5edfc98c2fa4d9713af9` |
| `n016.log` | `95e18b7fa55e84d4cd3f602a4b904ed6ce6babdd957509f00d2b2d3473d4c53a` |
| `diagnostic/case/result.json` | `fe7dc31fa33dda2904208f067283a31a45f01cbc17fae364701e42c6992d5499` |
| `diagnostic/case/hwp-save-notice.png` | `b200e0a5fabf50db6459ef886bb1b2ccc53ac423195cab2c76530d3a2233060b` |
| `diagnostic/case/hwpx-save-notice.png` | `3fc15a21dc4dbc658e5f0b4ab4dae2a21859b63e788be3069f09bbfc262f79b2` |

PID별 stderr는 같은 case 디렉터리에 있다. 외부 요청, 실제 Word·사용자 프로필, OS·ACL 변경, 새 빌드 및 공용 main·진행표·원격 변경은 없었다.
