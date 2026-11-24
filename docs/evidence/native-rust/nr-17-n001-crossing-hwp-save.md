# N001/G097 실제 표 프레임 교차

기준 `680243b0`, 전용 ref `codex/jueony-02-n001-intersection`. 기존 합성 `nr17-page-overlap.hwpx`를 현재 래퍼로 HWP 인코딩하고 실제 경로에 바인딩했다. 첫 쪽 표 프레임은 DIP 기준 `[32.01,171.10,89.50,34.13]`, `[36.28,171.10,89.50,34.13]`이다. X와 Y에서 모두 양의 교차 면적이 있고 두 프레임 모두 쪽 하단을 넘는다.

같은 형식 일반 저장과 다른 이름 저장은 성공했다. 재열기 시 두 쪽의 구조·표 소유·내용이 유지됐다. 사본과 일반 저장의 SHA-256은 모두 `0bb2e49cb5e2c2bf0cf6ba52a05d16414a11f829ce6d644defd48b3bd0c0bd0c`이며 사본 작성 뒤 바인딩된 원본도 그대로였다. 기존 복구·양방향 저장도 통과했다. 자동 방향 메타데이터를 넣은 교차 시료는 HWP Save As를 ContentLoss로 차단하고 원본 및 기존 대상을 보존했다. 이 실패의 원인은 변환 손실이다. HWP 내 소유 불명 및 편집으로 교차가 바뀌는 경우, Shell과 한컴은 미검증이다. 제품 코드를 수정하지 않았다.

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 기존 오프라인 캐시 및 격리 프로필을 사용했다. `build/rhwp-wrap/n001/run.ps1`로 빌드하고 `test.exe intersecting_hwp page_crossing_overlap --test-threads=1 --nocapture`를 실행했다. `tests.log`에서 3건 통과, 실패 0건.
