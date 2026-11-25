# NR-22 개별 연결 HWP/HWPX 두 파일 검색

기준 `1d4442f4bce75ed3262134e62b876408d501480b`. 기존 참고 자료 선택창에서 개별 연결 HWP/HWPX를 선택하면 해당 업무의 개별 연결 네이티브 파일들이 오른쪽 목록에 표시된다. 명시 선택한 한 개 또는 두 개를 같은 업무의 한 검색 색인에 넣는다. 폴더 검색과 Excel 단일 선택은 기존 경로를 사용한다.

검색 결과의 출처는 색인 참조 ID에서 각 등록 ID 및 파일 ID·SHA-256으로 추적한다. 표시명과 발췌가 같아도 결과를 유지하며 두 파일 검색은 행에 원본 경로를 표시한다. 읽기 전용 핸들을 검색 결과를 계산할 때까지 보유하고, 미리보기·승인에서는 선택한 출처를 다시 확인한다. 재검색은 새 색인 ID를 발행하며, 현재 업무나 연결 상태가 바뀌면 이전 결과를 사용할 수 없다. 두 파일에 기존 파일당 32 MiB 및 색인 합계 제한이 적용된다. 읽기와 추출은 기존 개별 연결 경로와 같이 동기식이다.

합성 회귀는 HWP/HWPX의 동일 표시명·동일 값 결과 두 건, 잘못된 출처로 교차 검증 거절, 무답, 재검색 뒤 이전 인용 거절, 업무 전환·해제 및 두 원본의 바이트 보존을 검증하도록 작성했다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native two_registered_sources_keep_duplicate_hits_bound_to_each_original -- --test-threads=1
```

`git diff --check` 통과. 기존 공유 캐시의 직접 Windows 타입 검사 시도는 제품 코드에 도달하기 전에 엔진 및 의존성 메타데이터 불일치(`E0463`, `E0460`)로 중단됐다. 같은 기준의 일관된 캐시가 준비되면 위 표적을 실행해야 한다. 제품 UI 및 합성 엔진 실행은 미검증이며 전체 앱 재빌드와 외부 모델 호출은 없었다.
