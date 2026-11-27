# NR-26 80차 Paragraph 교정 검수

**기존 계획 12/12, 쪽 복사 보강 3/3 통과.** 교정 소스 `1cedfc7d83accfe9fa88e9b68ce0ef79df62be32`, 트리 `d9c4668c02fdfdf63fb68fb93e3edbb3d4a3e62d`. 동결본 `1ac52f3caa24d96bb74b2adebce1f7fc1adeb958`의 [최초 실패](nr-26-batch80-windows.md) 이후 `jueony.rs` 세 곳에서 네이티브 `Paragraph`를 직접 사용하거나 비교했다.

공식 rhwp 257 `ccf528d99a449241`, Windows GNU release offline/locked/jobs 1, 기존 캐시의 독립 사본을 사용했다. 일반·격리 전체 타깃 타입 검사와 시험 바이너리 링크는 모두 종료 0. 격리 앱은 `native-isolated-desktop-tests,model-loopback-tests`로 한 번 링크했다.

- 기존 12개 중 일반 파일 및 lib 2건과 격리 앱 9건, 총 11건이 최초 교정 실행에서 종료 0. N038은 `--ignored --exact`로 1건을 실행했다. G091 두 건, N015 그림쌍 및 현재 파일 재바인딩에는 부모·자식 각각 1건의 기록이 있다. Agent 메뉴 검증은 합성 프로필과 로컬 루프백을 사용했다.
- 남은 롤백 시험은 일반 lib에서 `NOT_LISTED`였다. 기존 결과를 보존하고, 소유 모듈이 등록된 같은 격리 앱 EXE에서 `agent_review::tests::batch_rolls_back_earlier_tool_when_a_protected_target_fails --exact --include-ignored`를 비GUI 단위 시험 1건으로 실행해 종료 0을 확인했다. 이 건은 기존 12개에 포함된다.
- 추가 `--test native_body_page_text_copy` 3건은 각각 `--exact` 한 건과 종료 0을 확인했다. 증표가 바인딩된 쪽 텍스트 옮기기·Undo, 같은 문서 선택의 굵기 보존과 지원 밖 서식 거절, 두 문서의 해석된 정의 일치 조건을 검증했다.

합성 시료 62개는 기본 시험과 쪽 복사 보강 전후 일치했다. 최초 동결본의 원시 로그를 포함한 보존 자료 81개도 변경 0이었다. 원시 경로는 `build/nr26/batch80-paragraph-fix`. 기본 일반 시험 로그는 stdout과 stderr를 합쳐 보존했고, 격리·별도 추가 시험은 분리해 보존했다.

글상자 스토리 범위 `f0d54ccb7`, 쪽 삭제·복사 증표 `7bf0149d5`, 표 비교 `47a538d2b`, 그림 핸들 조회 대체 `939917931`을 로컬 `main`에 반영했다. 검수 소스의 앱·래퍼 트리와 일치한다. 작업 저장소에 최초 실패 30개와 교정 검수 123개를 지문 대조하여 각각 보관했다.

| 증거 | SHA-256 |
| --- | --- |
| 교정 소스 아카이브 | `e24e3cc10805330e31381935cea11d2b243c725e1e9cee5edecd40c905737b3b` |
| `results.json` | `7681c85f3b0e3b7c2ebbbfdae127cde7fc520fa1f39d5d48287b6a85f1bf8672` |
| `agent-review-registry/result.json` | `7b80a986155e8b65c5fd241e3dbd9722420d3c076745bbcf31c4acc503ee4f27` |
| `copy-proof/results.json` | `af1cbeea924209233a24cf365ce10837666f74ecd4f729b12f30141123b62223` |
| 격리 전체 타입 로그 | `ffbf9e6547850bca3cf74d88ff4d8731899bba03493e6343e259d66f20563490` |
| 일반 전체 타입 로그 | `395879d79478019d3a19d7ad9bc179f453425123dd66a60d6baba1b507bb00e0` |
