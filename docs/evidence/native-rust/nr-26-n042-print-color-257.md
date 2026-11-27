# NR-26 N042 공식 257 Print 페인트 추적

고정 probe `3bd51cc46b3e1889b5ac1c98e28045685d9c1ccb`와 이전 `aa5c7837` 릴리스의 공식 rhwp 257 `ccf528d99a449241` rlib를 사용했다. 기존 UCRT 라이브러리를 명시한 rustc 직접 링크 1회가 종료 0. Cargo 빌드 없이 합성 `win32-input-field.hwp`와 `.hwpx`에서 각 1회 `--trace-print-paint`를 실행해 모두 종료 0이었다.

| 관측 | 양형식 공통 |
| --- | --- |
| 실제 선택한 이모지 | Segoe UI Emoji, glyph 2317, `color_glyph=true` |
| SVG 그룹 bbox (left, top, right, bottom) | (128.93150, 132.33261, 142.06847, 145.46957) |
| 텍스트 캔버스 bbox | (126.346664, 133.89297, 144.65396, 146.40599) |
| 펼친 페인트 노드 | path 15개, 방사형 그라데이션 12, 선형 그라데이션 2, 단색 1. image 노드 0개로 image bbox 관측 없음. |
| PDF | 재생 PDF가 동일 실행의 네이티브 PDF 및 기존 두 릴리스 표본과 바이트 일치. 각각 12,165바이트. |

경로별 fill과 로컬 bbox, 그룹 변환은 두 형식의 동일 stdout에 기록했다. 이 실행은 단일 이모지의 펼친 SVG 페인트 트리를 다뤘으며 최종 PDF의 가시 색상은 미검증이다. 새 PDF SHA-256은 두 형식 모두 `ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef`다. 원본, 기존 PDF 및 이전 추적 로그를 포함한 58개 입력 파일의 전후 지문은 일치했다.

원시 경로 `build/nr26/n042-print-color-257`. 결과 JSON SHA-256 `df3c59e583b4696f85479737c0acb1914dc2497c86e7b78541ff2973321a2b80`, 양형식 stdout SHA-256 `72af5efa669042ac862f1e812e44df0ad06d6f3e1392e88b30228d9284af0d92`. 84차 검수와 독립 실행한 명령·로그·PDF 21개를 작업 저장소 `build/nr26/preserved-n042-print-color-257`에 지문 대조 후 보관했다.
