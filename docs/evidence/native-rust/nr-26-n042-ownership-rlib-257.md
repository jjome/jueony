# NR-07 N042 Print 글리프 소유 표식의 오프라인 검수

공식 257 `ccf528d99a449241`의 새 폐기 복사본에 시험 패치를 적용했다. 최초 `--lib` 시험 방식은 오프라인 캐시에 개발 의존 `async-trait 0.1.92`가 없어 의존 해결 종료 101이었다. 개발 의존 없이 두 형식에서 같은 단언을 실행하는 일반 rlib 후보 `058ed64c40157fe0832a5f62eab83c97b1accf70`를 별도 복사본에 단독 적용했다.

후속 일반 Windows GNU rlib 빌드와 작은 독립 probe 링크는 종료 0이었다. 합성 HWP와 HWPX 각각을 읽었고, 둘 다 SVG 생성 전 Print 트리의 `candidate`가 `Err("group")`를 반환해 종료 101이었다. `svg_layer_n042_test.rs:108`의 단언이다. 어느 group이 걸렸는지 최초 로그에는 없으며, 아직 소유 ID, 폴백 글리프 위치와 PDF 바이트 대조에 도달하지 않았다. 다음 확인은 같은 공개 Print 트리에서 ancestry·clip·텍스트 run 소유만 읽는다.

공식 준비본과 시험 입력의 전후 기록 SHA-256은 모두 `f6488a55109ad9954aa9939d4efcd93b54c7cc6d626819c8d3ba01883bf6413f`였다. 로컬 `build/nr26/preserved-batch93-n042-rlib`에 원시 기록 29개를 지문 대조해 보관했다. 최초 의존 오류는 `build/nr26/preserved-batch93-engine/n042-build.stderr.log`에 있다. 실제 PDF 출력 교정은 별도다. [색상과 검색 텍스트의 합성 PDF 대조](nr-26-n042-colored-slot-svg-resources-257.md)
