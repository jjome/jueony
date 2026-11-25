# NR-18 N016 루트 표 셀 누름틀 좌표 조회

기준 `bedcb50552f484ce524ebd8c94bdd1f101db35f4`, 공식 256패치 엔진 `2d33cc40da36477e`. `EngineCellViewResolver::input_field_hit`는 현재 버전의 쪽 좌표에서 깊이 1 루트 표 셀 누름틀의 주소·제어 슬롯·ID·값 범위와 값 내부 UTF-8 오프셋을 읽는다.

기존 네이티브 히트 테스트의 셀 경로를 사용한다. 같은 쪽의 조판 텍스트 런에서 본문 문단, 표 제어 슬롯, 셀 인덱스, 셀 문단 및 문자 범위가 모두 일치하고 좌표가 그 런의 실제 필드 구간에 놓일 때만 반환한다. 같은 값의 다른 셀을 검색하지 않는다. 병합 셀, 중첩 경로, 조판 구간 불일치와 여러 런이 동시에 맞는 좌표는 거절한다. 일반 캐럿, 창 UI 및 저장 스키마는 그대로다.

```powershell
cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_cell_input_field_read -- --exact root_cell_input_field_hit_resolves_exact_layout_owner --nocapture --test-threads=1
```

실제 실행은 공식 엔진 캐시와 GNU rustc 1.93.1로 같은 표적만 빌드해 수행했다. 링크 전에 가용 메모리는 5,514,305,536바이트였다. 합성 HWP 및 HWPX 각각에서 값이 동일한 두 셀의 조판 좌표가 다른 셀 주소·ID와 올바른 UTF-8 오프셋으로 연결됐다. 셀 밖·셀 여백·잘못된 쪽, 이웃 셀 주소로 바꾼 필드 ID 조회, 현재 문서 수정 후 이전 리비전의 해석기를 거절했다. 1건 통과, 0건 실패(8.00초). 최신 Win32 창 연결과 내부 선택은 이 표적의 범위 밖이다. 기존 `selection_read.rs`의 미사용 import 경고 한 건이 있었다.

실행 로그 `build/nr25/n016-bedcb505/target.log`, 링크 전 메모리 `build/nr25/n016-bedcb505/memory.log`.
