# NR-21 N029 쪽 감추기 변경 비교

기준 `07ca02b2b0c2e6239781cc4b09d5edf246dd4c31`. 기존 A041 비교는 변경 여부와 관계없이 여섯 설정을 모두 표시하고 대상의 쪽 번호만 보여 줬다. 양쪽 패널에 이미 포착된 물리 쪽, 구역, 본문 문단 번호를 표시하고, 현재값과 제안값이 다른 항목만 같은 순서로 나열한다. 승인, 대상 재확인, 적용 및 Undo는 기존 경로를 사용한다.

## 재현

Windows GNU Rust 1.93.1, `2d33cc40da36477e` 256패치 엔진과 작업트리 전용 캐시. 합성 파일과 폐기 프로필을 사용한다.

```powershell
cargo test --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests n029_page_hide_review_shows_only_changed_flags_at_the_captured_anchor -- --ignored --test-threads=1 --nocapture
```

시험은 모델 작업을 시작하지 않고 프로덕션 승인 화면에 합성 로컬 대상을 전달한다. HWP는 기존 적용 제한을 확인하고 HWPX는 실제 비교창, 별도 편집 취소·승인, 잘못된 탭 거절, 같은 형식 사본 재열기, 이웃 페이지 보존, 원본 바이트와 단일 Undo를 확인한다.

오프라인 표적 빌드 성공. 시험 1개 통과, 실패 0개. 두 비교 패널에서 `2쪽 · 1구역 · 본문 2문단`과 바뀐 두 항목(머리말과 채우기)의 표시·감춤만 읽혔다. `build/g124/n029-page-hide-test.log` SHA-256 `24fd610b88c81a43a5cdb253d4a8a2abc07d8a734fba642212d1fd40eec0f8bd`. 전체 시험 모음과 운영 모델은 미실행이다.
