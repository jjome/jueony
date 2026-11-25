# NR-11 A030 keep 플래그와 페이지 나눔 경계

기준 `733cc726d429e612281b665f09aafc61e49641af`. 고정 엔진 공개 `DocumentCore::apply_para_format_native`는 `keepWithNext`와 `keepLines`를 받아 문단 모양의 `attr1` 비트 17·18을 각각 갱신한다. 같은 형식의 HWP·HWPX 저장 후 공개 모델에 비트가 남는다. 기존 `rhwp-wrap` 백분율 줄 간격 표적도 해당 두 비트의 보존을 검증한다. 이번 재현은 보존과 페이지 배치의 효력을 구분한다.

합성 일반 본문의 한 구역·한 단에서 두 경우를 검사한다. `keepWithNext` 대상은 1쪽 끝 문단과 2쪽 첫 문단이다. `keepLines` 대상은 단독으로 1쪽에 들어가지만 앞 문단 36개 뒤에서 두 쪽에 나뉘는 일반 본문 문단이다. 각각 비트를 켠 사본을 같은 형식으로 재열고 `rhwp-wrap`의 캐럿 직사각형을 대조한다. 원본 입력은 메모리에 보관한다. 두 케이스의 실제 쪽과 좌표가 유지되면 재현은 현재 페이지 나눔 공백을 확인한 것이다.

공개 포트에서 비트를 입력할 수 있어도, 이 문서에서 기대되는 쪽 이동을 조판 경로에서 보장하지 못한다. 일반 본문 쪽 배치에서 두 플래그가 확실히 동작하는 범위를 확인할 때까지 메뉴 1686에는 편집 옵션을 열지 않는다. 저장·재열기와 스냅샷 복원은 검증하되 실제 앱 승인 취소·Undo, 별도 한글 앱의 조판은 범위 밖이다.

## 실행 근거

- [재현 소스](a030-keep-pagination-repro.rs)는 `rustc --edition 2021 --extern rhwp_wrap=<현재 래퍼 Rlib> --extern rhwp=<고정 엔진 Rlib> ... a030-keep-pagination-repro.rs`를 사용한다. 전용 worktree에서 `pwsh -NoProfile -File build/a030-keep-733cc726/build.ps1`로 Rust 1.93.1 Windows GNU 오프라인 캐시와 현재 래퍼를 링크했다. 종료 0, 빈 `build.log` SHA-256 `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`.
- `build/a030-keep-733cc726/repro.exe` 종료 0. 두 플래그와 두 형식의 네 경우에서 저장 비트, 다른 문단 모양 비트, 각 문단의 텍스트와 시작 글자 모양, 한 번의 네이티브 스냅샷 복원을 확인했다. `repro.log` SHA-256 `6a4b8b0668e78c6f0be31d3cec89cc5daaf51d2c9fe5a8ce659239ec3a63ac19`.
- 두 형식의 결과가 같았다. `keepWithNext`는 문단 시작 캐럿이 1쪽 986.3 DIP와 2쪽 132.9 DIP에 그대로 있었다. `keepLines`는 같은 문단의 시작과 끝이 1쪽 900.9 DIP와 2쪽 132.9 DIP에 그대로 남았다. 숫자는 양쪽 모두 페이지 로컬 Y다.
