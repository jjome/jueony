# 56차 N007 형식별 진단 준비

56차 stage3 641013bbb56e6c0c57c56420d4035a4f505abbe1을 보존했다. 해당 기준에 종전 N007 probe가 없어 895c015b의 table_columns.rs 시험 코드만 79468c25c로 적용하고, fcf386d6을 e5b71c9a4로 적용했다. 진단 패치의 stable patch ID는 3e74dfa859cb986646ead08b5b5079c99ffda3cc로 일치한다. 기준 대비 Rust diff는 table_columns.rs의 mod tests 한 구간이다. 공개 열 삽입·삭제의 병합 거절, G038 Rectangle 및 바탕쪽 제품 소스는 그대로다.

## 공식 래퍼 진단

기존 공식 래퍼 시험 바이너리의 해당 소스 빌드에서 각각 별도 실행한다.

- --ignored --exact rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwp --nocapture --test-threads=1
- --ignored --exact rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwpx --nocapture --test-threads=1

stdout은 최초 digest 단언 전 original_to_native와 native_to_reopened의 경로별 이전·이후 값을 출력한다. 관측 대상은 CTRL_HEADER payload·raw_ctrl_seal, TABLE 원시 속성·추가 payload, 객체 폭·높이, 생존 셀의 LIST_HEADER 폭 참조·헤더·추가 payload·보호 상태다. 값이 달라진 필드만 출력한다. 격자·조판·digest와 삭제 역연산·체크포인트 오라클은 유지한다.

55차 46643f79의 첫 HWP는 열 폭·표 높이 확인 뒤 metadata digest 불일치로 종료 101이었다. HWPX는 도달하지 않았다. 원래 895c015b와 55차 동등 적용본 529d7cef9는 55차 최종 반영 대상에서 제외한다. 이 ref의 선행 시험과 fcf386d6도 55차 제품 반영이 아닌 독립 진단 입력이다. HWP 실패의 원시 로그 지문과 관측 경계는 fcf386d6의 근거 문서에 보존했다.

이번 준비에서 git diff --check, 적용 패치 지문과 시험 모듈 범위를 정적으로 확인했다. Cargo·링크·실행은 하지 않았으며 양형식 결과와 제품 지원은 미확정이다.
