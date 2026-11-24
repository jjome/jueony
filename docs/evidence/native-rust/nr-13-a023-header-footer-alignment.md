# NR-13 A023 머리말·꼬리말 내부 정렬 승인

기준 `f3117723f4c617c7d1a0ee07ea64d277ebf84dc4`. 준비 엔진 `14adbbf83c779371` 255패치. 기존 수동 제품 명령과 래퍼에 가운데 정렬 저장 기능이 있다. 내부 typed 승인에 실제 정렬을 읽는 포트와 직접 소유 확인을 추가했고 기존 가운데 정렬 저장·Undo를 재사용했다.

현재 본문 쪽의 구역이 직접 소유한 전체 쪽 머리말 또는 꼬리말 중 내용이 있는 기본 단일 문단이 대상이다. 검토는 현재 정렬과 가운데 정렬을 돌려준다. 적용 직전에 편집기 소유권, 문서 리비전, 페이지·캐럿, 정의 위치, 문구와 정렬을 대조한다. 같은 정의가 적용되는 뒤 페이지도 가운데로 표시된다. 다른 구역의 별도 정의와 다른 슬롯은 그대로 유지한다. 기존 엔진의 상속 규칙에 따라 같은 정의를 상속하는 페이지는 그 정의를 따른다.

## 재현

Windows GNU Rust 1.93.1, 고정 엔진과 기존 오프라인 캐시를 사용한다. 합성 파일과 폐기용 `USERPROFILE`, `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP`로 두 표적을 실행한다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/g124/target --lib
```

Cargo가 출력한 두 실행 파일에 각각 `a023_ --test-threads=1 --nocapture` 및 `rhwp::header_footer::tests:: --test-threads=1 --nocapture`를 전달한다.

## 결과

Preview 시험 2개와 래퍼 시험 12개 통과, 실패 0개. HWP·HWPX에서 머리말과 꼬리말을 각각 승인해 첫째와 둘째 쪽의 대상 글줄만 가운데로 이동했다. 같은 페이지의 다른 슬롯과 별도 정의를 둔 셋째 쪽은 비교에서 일치했다. 같은 형식의 새 사본을 열어 둘째 쪽의 원문과 저장된 정렬을 확인했다. 취소, 쪽 이동, 다른 편집기, 실제 리비전 변화, 홀수 쪽 전용 슬롯, 여러 문단·잘못된 정의 슬롯은 거절됐다. 적용은 한 리비전을 만들었고 Undo 한 번으로 세 쪽의 레이아웃을 복구했다. 입력 파일 바이트를 보존했다.

- `build/g124/a023-preview-test.log` SHA-256 `abf7872734265e8200c0834dc3e4862341f085f907dd7a22049adc785bfca1cc`
- `build/g124/a023-wrapper-test.log` SHA-256 `2724183781285033990ca815b371ccbe142ef7392a7c1441f3053a3145f0ed66`

정규 AI 메뉴와 공급자는 범위 밖이다. 실제 한글 앱, 암호화 문서, 전체 Cargo 검사는 미실행이다.
