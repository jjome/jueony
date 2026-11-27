# NR-26 N042 컬러 슬롯 합성 실험

**HWP·HWPX 모두 probe 종료 101. PDF 검증 미도달.** 고정 실험 소스 `ed62f5dfbe3ee55dee5c62496b056c4169460c35`, 기존 휴대용 `aa5c7837` 공식 rhwp 257 `ccf528d99a449241` rlib와 명시 UCRT. Cargo 없이 직접 rustc 링크 한 번을 실행해 종료 0을 확인했다.

두 형식에서 별도 stem으로 `--trial-colored-slot`을 실행했다. 두 경우 모두 Print의 단일 텍스트 run까지 확인한 뒤 고정 probe `nr-07-5fb5318aa-pdf-glyph-metrics-proof.rs:121`의 SVG 조상 검사에서 중단됐다. 이모지 노드 자신 또는 조상에 `transform`이나 `clip-path` 속성이 없어야 한다는 단언이 실패했다. 원시 로그만으로 어느 속성·노드가 원인인지는 분리할 수 없다.

새 control·hidden·trial PDF는 생성되지 않았다. 번들 pypdf 6.21.4, pdfplumber 0.11.9, Pillow 13.0.0 가져오기는 성공했다. PDF 검증기, 144/288dpi Poppler 렌더, 좌표·가시 획 판정은 모두 `NOT_REACHED`다. 단언이나 검증 조건을 변경하지 않았다. 합성 입력, 이전 PDF 및 이전 추적 자료를 포함한 81개 보호 파일의 전후 지문은 일치했다.

원시 경로 `build/nr26/n042-colored-slot-trial-257`. 작업 저장소 `build/nr26/preserved-n042-colored-slot-trial-257`에 원시 파일 23개를 지문 대조해 보관했다. 후속은 조상 변환과 클립을 보존하는 조건, 대상 이모지와 뒤 한글의 원점, 두 추출기의 한 줄 텍스트를 같은 시료에서 확인한다.

| 증거 | SHA-256 |
| --- | --- |
| 소스 아카이브 | `17fe747f056574158ef5b99d46e3bf2b14aa20d7f01282543e8c0d4901661565` |
| probe EXE | `56434c4c33b9b299e801fa50cf6cccbc1775b0928f600e7b32ebbba70bff4b2c` |
| 결과 JSON | `a5898f90f7435070564af686432a9676013ed5df1d69589cba9eec4cedd2c4c1` |
| HWP 최초 stderr | `06bae45f959a730bf481a67ac7b15c2ada2fcd152cdf92bbb4052302e2cec7d6` |
| HWPX 최초 stderr | `7211bcf1a0476ce08fe757894519c326e361eb266aa698c99ff3bdc562c76fa9` |
