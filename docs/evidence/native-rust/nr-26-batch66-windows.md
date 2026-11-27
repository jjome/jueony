# NR-26 66차 Windows 실행 근거

승인 main `a14e20cdfeb22e584109f89a5b4187d1bd92562e`, 실행 동결 `fa69d49d17b224d4b2951540641e9ccabd6deceb`, 트리 `fdcdbd8197f0aef7d30920ebdb87b9afcda295b4`, 아카이브 SHA-256 `B754480F6B7ADBE725BF499AD2AE0745FD5CBC548090482EB6BDF9F2562256E3`. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 격리·일반 전체 타입, 격리 앱 단일 링크, 기본 라이브러리·파일·앱 bin을 순차 실행했다. 두 타입과 모든 링크 exit 0. 드라이버 종료 0과 별도로 아래 개별 실패 두 건을 기록했다. 소스 수정은 없었다.

| 실제 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 9 | 0 |
| 기본 라이브러리·파일·앱 | 3 | 2 |
| 합계 | 12 | 2 |

- N015 v12는 HWP/HWPX 각각 두 순서의 실제 재시작과 첫 paint에서 동일 바이트 물리 파일 교체 거절을 통과했다. v12 둘째 수식 payload 불일치의 쌍 전체 거절과 기존 단일 증표의 둘째만 거절, v9 그림 쌍·단일 그림·v10 수식·v11 혼합·Direct2D 재생성 대조도 통과했다.
- R01 `native_file_flow`의 `closed_document_version_cannot_save_after_reopening_the_same_file`은 양형식에서 닫힌 문서 버전의 저장 및 Save As 거절, 현재 바인딩의 새 출력과 재열기, 원본 보존을 확인했다.
- N004 정규 bound 시험은 한 개정, 바인딩, Undo/Redo, 저장·재열기 조판과 앞 문단 대조까지 진행했다. `n004_merged_paragraph_bound_test.rs:93`에서 병합 셀 둘째 문단의 일반 `cell_paragraph` 읽기가 `Err(InvalidRange)`를 반환했다. 기대값 `Ok("뒤 셀")`. 이후 단언은 도달하지 못했다.
- N007 빈 꼬리 HWP 엄격 `--ignored` 진단은 제품 준비의 보호 거절, 시험용 엄격 사전 검사 두 비교, 시험용 승인과 저장·재열기 조판 검사까지 진행했다. `agent_simple_column.rs:133`에서 병합 대표의 일반 `cell_paragraph` 읽기가 `Err(InvalidRange)`를 반환했다. 기대값 `Ok("병합🙂")`. 이후 빈 열·이웃·Undo/Redo·최종 바이트 단언은 도달하지 못했다. 기존 평면 A036 HWND는 통과했다.

원시 경로 `build/nr26/batch66`. 정확 FQN, 명령, 실제 건수, exit, 원시 지문의 `results.json` SHA-256 `991E1A5B91E0A03DBAA195020ED672E3D54E97D4932479930BB41EF55FBB5ECC`. N004 최초 exit 101 로그 `FD90E098D8E4035ACE81AAF7304AB2B55CA93A0A9D125CCE1CCE591601C10EAD`, N007 최초 exit 101 로그 `623318806724C4C26B048C0805198159DE491D88D500A94B0639EE4C1E0315BB`. 격리 EXE `EB4491A3949BE8BB7C0DA5D9A71094A3685C5BCC66EF3ED1A719CD92C6EFCAFB`. 격리 타입 로그 `FDEE8BBCA795D8D20C77BAD9B93CB2F3326E9A6FBA206B2B95C4215DC21F2D7D`, 일반 타입 로그 `AEC89FE88B6B4882076819389721312C060F5B56E536470E71735E5C19DC7CF3`. 폐기 시료 23개 및 이전 증거 보존 목록 1,920개에 전후 차이가 없었다. 시료 목록 SHA-256 `6962170BD520A16E9ACD6066FE852E07D8625139B785AAC71EE30A62DE89A2BD`. 사용자 문서·외부 서비스·운영 설치를 사용하지 않았다.
