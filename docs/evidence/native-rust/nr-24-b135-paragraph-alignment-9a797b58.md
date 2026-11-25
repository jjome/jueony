# NR-24 B135 열린 문서의 본문 정렬 비교

기준 `9a797b58a57be7bacc650d3e10734f91ce468936`. `DocumentComparison::paragraph_alignment_changes()`가 기존 본문 텍스트 정렬에서 동일 문구로 대응되는 문단의 정렬 값과 각 문서의 문단 주소를 반환한다. 실제 속성 값은 기존 엔진-backed `Jueony::paragraph_alignment`를 읽는다. 기존 텍스트 hunk, Unicode 범위 및 평면 표 텍스트 결과는 유지된다. 엔진이 정렬을 읽을 수 없는 문단은 이 추가 결과의 대상에서 제외한다.

합성 HWP와 HWPX 각각에서 같은 본문 세 문단을 저장하고 두 버전으로 재열었다. 텍스트 hunk 하나가 동일이며 둘째 문단에서만 왼쪽→오른쪽 정렬 변경 한 건을 확인했다. 열린 상태에서 비교 전후 두 문서의 인코딩과 Undo 부재를 대조했다. HWPX의 최초 출력과 재열기 직후의 재인코딩은 달라질 수 있어, 비교 작업의 효과를 재열기 이후 동일 객체에서 비교했다.

Windows GNU 오프라인 캐시로 격리 타깃을 실행했다. `build/rhwp-wrap/nr24-compare-format/run.ps1`은 기존 준비 엔진과 별도 래퍼·앱 테스트 바이너리를 사용한다. 최종 실행 시작 전 가용 메모리는 3,875,136 KiB였다.

```powershell
& 'build/rhwp-wrap/nr24-compare-format/compare.exe' --test-threads=1 --nocapture document_compare::
```

이번 범위는 동일 텍스트로 대응된 본문 문단의 정렬이다. 문자 서식, 표 셀 서식, 내용 변경과 서식 변경이 동시에 발생한 문단, 복합 개체, Win32 결과 표시와 버전 저장소는 미검증이다.

최종 표적 6건 통과. final.log SHA-256 59560478cd7bd7f40294c6e4f6e6ba2d10336a7619b875372905212d79110fc3.
