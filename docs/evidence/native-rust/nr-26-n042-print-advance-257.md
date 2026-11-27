# NR-26 N042 공식 257 Print advance 추적

고정 probe `d6b2db5ffff5294fdb6857bab6149653a7fad83d`를 `aa5c7837f99b1be3f1298eca389f98b96fefe455` 휴대용 릴리스의 257 엔진 `ccf528d99a449241` rlib에 직접 링크했다. 첫 두 rustc 링크는 `__p___initenv`, `_crt_atexit` 누락으로 종료 1이었다. 이 두 심볼을 제공하는 기존 LLVM-MinGW `libucrt.a`를 probe 링크에 명시하자 종료 0이었다. 제품 소스·의존성은 그대로 사용했고 Cargo는 실행하지 않았다.

두 합성 형식의 `--trace-print-advance`는 각각 종료 0이며 관측이 같았다.

| 단계 | HWP 및 HWPX |
| --- | --- |
| Print 원본 | node 6, 단일 `가😀기존나다` run, bbox.x 113.386667, `layout_positions=None` |
| 메트릭 재계산 | 😀 12.960000, 다음 '기' 19.626667의 run 내 위치 |
| SVG 원점 | 😀 x=126.346667, '기' x=133.013333, 차이 6.666667 SVG 단위 = 5.000000pt |
| 실제 선택 폴백 | Segoe UI Emoji, glyph 2317, 2812 font units, advance 18.307291 SVG 단위 = 13.730468pt |
| 폭 차이 | 폴백이 SVG에 할당된 5.000000pt보다 8.730468pt 넓음 |

Print 위치 배열이 두 시료에서 비어 있었고, 메트릭 재계산이 짧은 슬롯을 만들었다. probe 재생 PDF는 동일 실행의 네이티브 PDF, 기존 릴리스 PDF와 각각 바이트가 동일했다. 두 새 A4 1쪽 PDF는 각각 12,165바이트, SHA-256 `ea405a3f5f266e3be65c9d2578d3a5f177d73c34cec2c952b88bbcb8bd934cef`. 144dpi Poppler 렌더 두 개가 바이트 단위로 일치했으며 기존 이모지와 다음 글자의 겹침이 재현됐다. D2Coding 폴백 경고는 stderr에 보존했다.

원본 HWP `01fa85048a4095d8e62c82d70085a5d1e986186c06fa115199b156fdf73e79ee`, HWPX `ed745c53062ea830f0c2468f0c1689638b671be0015314ee968d446cf3beec32`, 이전 PDF, manifest, rlib의 전후 SHA-256이 일치했다. 원시 결과는 `build/nr26/n042-print-advance-257`. `results.json` SHA-256 `fa0a3cf3dc2822b55f0ea8ca9f19f2da1775d4a08caecb9df5ddb3db354539a8`. 83차 시험과 독립 실행한 명령·로그·PDF·PNG 33개를 작업 저장소 `build/nr26/preserved-n042-print-advance-257`에 지문 대조 후 보관했다.
