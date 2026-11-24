# NR-22 N034 · XLSX 금액·날짜·단위 인용

기준 커밋은 `a9741abaf109d03f29804e6949d8295a74478a87`이다. [Windows 앱 회귀 테스트](../../../apps/editor-native/src/reference_office_selection_tests.rs)는 임시 폴더에 합성 XLSX를 만들고 연결된 참고 자료 검색을 실행한다.

- 일반 숫자 `48760.25`, ISO 날짜 `2026-11-25`와 단위 텍스트 `원/명`을 각각 이전 시트의 12행과 현행 기준 시트의 11·12행에 중복 배치한다. 세 검색어마다 정확히 세 후보의 시트명, 셀 주소, UTF-8 범위와 미리보기 원문을 대조한다.
- 검색어마다 현행 기준 12행의 해당 열 한 건을 선택하고 해당 시트·셀과 발췌만 승인 객체에 들어가는지 검사한다. 같은 파일을 별도로 색인해도 이전 인용으로 승인을 만들 수 없다.
- 승인 후 숫자·날짜·단위는 그대로이고 대상 시트 이름만 바뀐 파일로 교체하면 기존 승인이 거절된다. 정상 선택과 교체 거절 모두 파일 바이트를 비교한다.

준비 엔진 `51a97fdb577378f1` 및 오프라인 Windows GNU 캐시를 사용한다. Cargo 재현 명령은 아래와 같다.

```powershell
cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n034-xlsx/cargo-target --bin jueony-editor-native reference_selection_dialog::office::tests -- --test-threads=1
```

검사는 일반 숫자의 저장 값, XLSX의 명시적 `t="d"` 날짜 및 텍스트 단위를 다룬다. 사용자 지정 표시 형식, 일련번호의 날짜 변환, 수식, 실제 창 조작과 모델 호출은 실행 범위 밖이다.

2026-11-25 Windows GNU Rust 1.93.1에서 준비 엔진 패치 254개를 대조했다. 엔진과 앱을 오프라인 캐시로 다시 빌드하고 아래 명령을 실행했다.

    build/nr22-n034-xlsx/reference-window-tests.exe reference_selection_dialog::office::tests --test-threads=1 --nocapture

2건 통과, 0건 실패, PDF 도구가 필요한 혼합 자료 검사 1건 제외. 신규 XLSX 검사에서 후보 9개, 정상 승인 3개, 독립 색인의 이전 인용 거절 3개와 파일 교체 후 승인 거절 3개를 확인했다.

- 실행 로그 build/nr22-n034-xlsx/test.log · SHA-256 bb55cb81c81a114ea47c49a36774ddad62c94b48bbc5d4b3dd07000a97bb09be
- 엔진 매니페스트 대조 로그 build/nr22-n034-xlsx/engine.log · SHA-256 a7d10526c61a2030bfd189b499c4dbf7c1a505786b08c0f3e4e0ccf5ad6c9361
