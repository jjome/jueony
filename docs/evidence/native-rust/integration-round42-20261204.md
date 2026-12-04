# Windows 전체 회귀와 공용 컨트롤 6 선택 방향 수정 (42차) · 2026-12-04

[41차 전체 회귀](integration-round41-20261204.md) · [N023 혼합 DPI·공용 컨트롤 6](nr-16-n023-mixed-dpi-20261204.md) · [N047 라이선스 고지](nr-25-n047-license-notices-20261204.md) · [진행표](../../native-rust-progress.md)

## 전체 회귀

41차 뒤에 들어간 N020·N021·N023·N047 변경(찾기 대화상자 표시, 공용 컨트롤 6 매니페스트, Rust 크레이트 고지, 도움말 메뉴)을 모두 담은 `b03ce7261`에서 `safe-tests.ps1 -Steps Wrapper,EditorFeatures,EditorDefault`를 실행했다. 툴체인은 Rust 1.93.1 `x86_64-pc-windows-gnu`와 llvm-mingw 20261117이다.

| 단계 | 통과 | 실패 | 제외 | 종료 코드 | 소요 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Wrapper | 470 | 0 | 33 | 0 | 4.7분 |
| EditorFeatures | 2,051 | 1 | 463 | 101 | 48.7분 |
| EditorDefault | 1,618 | 0 | 69 | 0 | 18.2분 |

## 실패 한 건과 수정

`n014_reverse_selection_in_the_saved_second_text_box_paragraph`가 `(1, 7)`을 기대한 자리에서 `(7, 1)`을 받아 실패했다. 따로 다시 돌려도 같게 실패해 우연한 실패가 아니었다.

N023에서 넣은 공용 컨트롤 6 매니페스트는 `cargo:rustc-link-arg-bin`으로 링크되므로 `--bin jueony-editor-native` 단위 시험 실행 파일에도 들어간다. 공용 컨트롤 6의 EDIT는 이미 가진 범위를 `EM_SETSEL`로 다시 받으면 캐럿을 옮기지 않는다. 저장된 역방향 선택 (7,1)이 복원된 칸에 순방향 (1,7)을 지정하면 범위가 같아 캐럿이 왼쪽에 남았다. 그래서 문단 보기가 선택을 역방향으로 읽었다.

`2b1eb2e0d`에서 `story_dialog::set_edit_selection`이 범위를 고르기 전에 시작점으로 접도록 고쳤다. 대화상자 시작 복원과 다른 이름 저장 뒤 복원이 이 함수를 쓴다. 시험 드라이버도 원시 `EM_SETSEL` 대신 같은 함수를 쓴다. N023 기록에 있던 "단위 시험은 매니페스트 없이 만든다"는 잘못된 문장도 바로잡았다.

| 확인 | 결과 |
| --- | --- |
| 실패한 시험 단독 재실행(수정 전) | 같은 단언에서 실패 |
| `n014_` 시험 14개, 제외 시험 포함(수정 후) | 실패했던 시험 포함 11 통과. 실패 3개는 보존 B145·04·17 고정 파일이 필요해 회귀에서 제외되는 시험이다. |

## 수정 후 전체 회귀

`2b1eb2e0d`에서 같은 세 단계를 다시 실행했다. 모두 통과했다.

| 단계 | 통과 | 실패 | 제외 | 종료 코드 | 소요 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Wrapper | 470 | 0 | 33 | 0 | 4.6분 |
| EditorFeatures | 2,052 | 0 | 463 | 0 | 49.2분 |
| EditorDefault | 1,618 | 0 | 69 | 0 | 18.2분 |

41차보다 EditorFeatures는 5건, EditorDefault는 5건 늘었다. N047 시험 5건(고지 읽기 4건과 도움말 메뉴 1건)이 두 묶음에 더해졌다. 부모 프로세스의 `0xc0000409` 종료는 두 실행 모두에서 나타나지 않았다.

## 결과 지문

| 기록 | SHA-256 |
| --- | --- |
| 전체 회귀 요약 | `14f79a2eec8a5fa77e45eee015a9e5c4e10ee9e661ab675bb11ec39ac5795b8b` |
| Wrapper 기록 | `20fde696235a8f642b972632263d8db3706406c46ca66fb090357e1b3f18ef7c` |
| EditorFeatures 기록 | `194d7ea2676c6f2099fce16eb02acd915fc3b22b81775486aa1189859b770c27` |
| EditorDefault 기록 | `b0507e38b20d1b063b560177bfa1084cad127ca0f96eb4bedeb935fc1882e706` |
| n014 시험 기록(수정 후) | `f906e2b4758f18ae4f189a310d4b97aeebdc62f57f173d9764a2c42c21f134db` |
| 수정 후 전체 회귀 요약 | `7604adcd57ff6e762fb3c7c325f04fbd4aaa435e6cf1e48d11c5266e0289d16a` |
| 수정 후 Wrapper 기록 | `985849ee05aa94d992a1be1421caa1089b6a56d13fffa084e15911fdc458876d` |
| 수정 후 EditorFeatures 기록 | `fbc78cdb54d06781b6041b795af13c6d1b3ed493f0ebc8bff16b3be6578b9870` |
| 수정 후 EditorDefault 기록 | `78d022d19e4c204790ef55bcf83b390c64cb9b7094e06126655475c7a054969a` |

n014 시험 기록 요약에는 시작 커밋 `b03ce7261`이 적혀 있다. 실행 당시 수정은 작업 트리에 있었고, 같은 내용이 `2b1eb2e0d`로 커밋됐다.

## 남은 것

- 실제 계정과 키(N024~N028, N028은 HyperCLOVA 키)와 로컬 모델(N037)은 사용자 자원이 필요하다.
- N042·N045는 추후 개발로 미뤘다.
