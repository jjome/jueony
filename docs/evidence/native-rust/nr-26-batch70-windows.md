# NR-26 70차 Windows 실행 근거

승인 main `ff99d37ebf40f535685bd5128e6b0024a9b7c834`, 실행 동결 `128a564611f5947837d520e9650e5b0e7d555f82`, 트리 `366169a87738302c3548fa26fa466d142366afb7`, 아카이브 SHA-256 `5E3A7B80E91EF85459ABAAAA7C36DC6B280DA6F969CEC399D94C3A167CFE206E`. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 격리·일반 전체 타입, 공식 래퍼, 격리 앱 단일 링크, 기본 앱 lib 및 bin 순서. 두 타입과 링크는 exit 0. 제품과 시험 소스 수정은 없었다.

| 실제 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 8 | 0 |
| 기본 앱 lib 및 bin | 4 | 0 |
| 공식 래퍼 | 2 | 1 |
| 합계 | 14 | 1 |

- N007 일반 빌드의 `agent_review::agent_simple_column::n007_a036_hwp_no_trailing_body_strict_preflight`는 `--exact` 한 건이며 `--ignored`를 사용하지 않았다. 실제 prepare·승인 경로와 HWP/HWPX 보호 경계를 통과했다. 격리 시험은 합성 HWP 동의·취소·재실행, 기존 평면 A036·A038 및 수동 대조를 통과했다. 숨은 꼬리 공식 래퍼는 `--exact --ignored`로 통과했다.
- N015 COLORREF 보정 뒤 양형식 세 개체 한 프레임과 클릭 순서가 통과했다. v12 두 순서 재시작과 첫 paint 동일 바이트 교체 거절도 통과했다.
- N011 HWP와 HWPX의 공식 래퍼를 동일 EXE에서 각각 독립 실행했다. HWP exact와 기존 NFC·다음 스타일 HWND는 통과했다. HWPX만 exit 101. `paragraph_alignment.rs:2827`에서 원본 구역 증명은 `UnsupportedContent`를 반환했고, XML head 수 10과 카탈로그 `editable=true, id=2, startNumbers=[1,1,1,1,1,1,23]`가 기록됐다. 이 HWPX 일치 가져오기는 승인 근거에 포함할 수 없다. 최초 원시 SHA-256 `183FF647317BE4A7CAB46EB78FEE3E6E0D6D57D06CA60C3A29FC70C20FD2F495`.
- R11 브라우저 v1 JSON 거절과 기존 native v1 매크로·양식 포트 재열기, 미리보기 읽기 전용·업무 범위 가져오기를 각각 통과했다.

원시 경로 `build/nr26/batch70`. FQN, 명령, 실제 건수, 종료, 지문의 `results.json` SHA-256 `A6DD6D30EDFF53A7008A58D7A7AB2A5F93600856067BE9D4AFBD1F43901C8E63`. 격리 EXE `B55C1EDA68A6A3B43EF659FA4ECF74AB0880BC7F47C704A35890FCA2B1973D80`, 격리 타입 로그 `074838148C84F2E81AA0272ECD42C3F9B921FBAA015A9E9DFC84B77EB17346FC`, 일반 타입 로그 `31F792B5C9109EBA93CAE2BA457EAEF7B98EEBA629D200A425604EA733475898`. 시료 26개, 보존 목록 2,949개에 전후 차이는 없었다. 운영 파일, 실제 제공자 및 외부 시스템은 사용하지 않았다.
