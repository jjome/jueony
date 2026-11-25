# NR-18 N016 깊이 1 루트 표 셀 누름틀 읽기

기준 `84253cc326e8ba99333079c302c57aa0816b037d`. Jueony의 읽기 포트는 현재 문서 리비전에 대해 루트 표, 병합되지 않은 행·열, 셀 문단, 필드 제어 슬롯 및 0이 아닌 ID를 대조한다. 기존 엔진 모델에서 하나의 ClickHere 제어와 단일 필드 범위를 확인하고, 문단 기준 UTF-8 바이트 범위 및 값을 빌려 반환한다. 빈 값, 내부 슬롯, 일치하는 ID가 없는 후보는 거절한다. 문서·업무 파일 연결, 방향 선택 복원 및 값 편집으로 이어지는 UI는 후속 범위다.

## 오프라인 표적

```powershell
cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_cell_input_field_read -- --exact root_cell_input_field_read_survives_same_format_reopen --nocapture --test-threads=1
```

실제 실행은 위와 같은 통합 표적을 Rust 1.93.1 GNU의 직접 rustc로 링크해 수행했다. 공식 256패치 엔진 `2d33cc40da36477e`의 캐시 아카이브 SHA-256 `4e551c6ae8ba8805064a74eab8f8f3729eb3e00d999d15b7e5d794857b2cf406`을 대조했다. 마지막 링크를 시작하기 전 가용 물리 메모리는 5,318,627,328바이트였다. `build/nr25/n016-84253cc3/retest-final.log`에서 1건 통과, 0건 실패(0.31초)를 확인했다.

합성 HWP 및 HWPX에서 같은 값의 두 인접 셀의 주소·슬롯·ID와 이모지가 포함된 UTF-8 범위 3..13을 대조했다. 이웃 셀 주소에 기존 ID를 넣은 조회와 ID 0 조회를 거절했다. 같은 형식으로 인코딩한 뒤 별도 문서로 다시 열어 같은 주소와 값을 읽었다. 그 문서의 일반 본문을 수정한 뒤에는 이전 리비전 조회를 거절했다. 새 vendor 패치나 실제 사용자 파일은 사용하지 않았다.
