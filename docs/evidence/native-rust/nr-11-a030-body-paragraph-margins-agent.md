# NR-11 A030 본문 좌우 여백

기준 `37b7e6d3e441fcc6843d8ad20455c9968e606f9c`. 메뉴 `1686`에서 `8 12 6`은 현재 일반 본문 한 문단에 왼쪽 12pt, 오른쪽 6pt를 함께 적용한다. 각각 정수 0–999pt로 기존 수동 여백 범위와 같다. 한 단을 확인할 수 있는 구역에 한정한다. 로컬에서 문단과 값을 선택한 뒤 기존 N045 전송 확인을 거친다. 모델에는 고정 지시와 슬롯 0 도구 계약이 전달되며 별도 편집 확인에 좌우 여백의 변경 전후 값이 표시된다. 승인된 두 값은 기존 `set_paragraph_geometry` 호출 하나로 적용한다.

## 줄 간격과 keep 포트 조사

- 고정 엔진의 `src/document_core/commands/formatting.rs`에 있는 `apply_para_format_native`는 `lineSpacing`을 받을 수 있고 변경 시 대상 `LineSeg`를 다시 계산한다. `src/model/style.rs`의 `ParaShapeMods::apply_to`는 이 값으로 `line_spacing`만 갱신한다. HWP `src/serializer/doc_info.rs`는 `line_spacing`과 `line_spacing_v2`를 모두 직렬화한다. `src/parser/hwpx/header.rs`는 HWPX에서 읽을 때 비어 있는 `line_spacing_v2`도 채운다. 따라서 고정 API만 호출해 두 HWP 필드의 일치를 보장할 수 없다. 대상 다음의 저장된 줄 좌표도 별도 검증이 필요하다. 이번 후보에서는 줄 간격 편집 포트를 열지 않았다.
- keep **보존**은 기존 여백 편집의 `ParaShapeMods`가 대상 모양을 복제해 좌우와 이미 읽은 기하 필드만 지정하는 계약에 따른다. 래퍼는 대상 모양, 다른 구역과 자원 모델을 대조한다. 이번 Win32 합성 자료는 keep 플래그가 설정된 문서의 페이지 분할 동작을 따로 검증하지 않았다.
- keep **편집**은 엔진 JSON에 `keepWithNext`·`keepLines`가 있지만 본문용 공개 래퍼가 없다. 두 형식의 비트 저장과 페이지 경계 동작을 검증한 뒤 독립 포트로 연결할 수 있다.

## 검증

- `pwsh -NoProfile -File build/a030-margins-37b7e6d3/build.ps1`은 고정 오프라인 캐시와 현재 래퍼 소스로 표적을 빌드했다. 종료 0. `build.log` SHA-256 `d479bc0f66394e1e0cae6997004c526c8efc6e1fda5faeccbc9ebfb6a5a92f54`.
- `pwsh -NoProfile -File build/a030-margins-37b7e6d3/test.ps1`은 별도 데스크톱과 폐기 프로필의 합성 Win32 앱에서 `harness.exe --exact window::window_model_agent_test::window_agent_bookmark_test::body_paragraph_format_test::native_openai_a030_body_paragraph_format --ignored --nocapture --test-threads=1`을 실행했다. 종료 0, 표적 1개 통과, HWP·HWPX 각 25개 시나리오. `test.log` SHA-256 `0ce9952d39a118aa85ef2ab327610febd59f7f3c3bb31eef33fb851ad0909f01`.
- 왼쪽 12pt와 오른쪽 6pt 저장값, 본문 첫 줄 시작 X의 16 DIP 이동, 동형식 재열기 후 전체 텍스트 런 배치 일치 및 단일 Undo의 배치 복원을 확인했다. 이웃 문단의 텍스트·정렬·기하, 대상의 직접 문자 모양과 원본 바이트를 보존했다. 2단 합성 구역과 오른쪽 1000pt 입력은 모델 작업을 시작하기 전에 거절했다. 실제 공급자, 설치판, 전체 테스트는 미실행이다.
