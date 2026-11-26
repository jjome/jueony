# NR-17 G105 공식 257 저장 재검증

검사 소스 기준 `2df1ec6feaa0fb4f3459a846fab286d1130b9aac`. 체크리스트 G105의 한 쪽 Native HWP5 직접 본문, 캡션 소유 분리 및 일반 저장 계약을 이전 준비 시료·부호 오프셋·Win32 저장 근거와 대조했다. 공개 257 릴리스 영수증 `7942101f465ceb94173dd0b8ee363cae49786e65`의 RLIB를 읽기 전용으로 사용했다. 기준과 릴리스 조합 사이에 다른 제품 코드 변경이 있으므로 이 검사는 기준 소스의 표적을 공식 257 빌드에 연결한 결과다.

엔진 source ID `ccf528d99a449241`, 패치 257개, 준비 매니페스트 SHA256 `D6DAC3BAA7E2B64CE44CFECB2E7D0C1F2A60C1C8BC2BB89E804EA3A44D2B9293`. 링크한 앱 RLIB SHA256 `BDB1B1673D329411A18578264D6FC10A7A6A340005D965F5A2C4E7834BF7D8F7`, 래퍼 RLIB `BD328D7A309B32BF6AE9369E786C13F5BC7629CEAA9BD94A8E787D94003A476B`. 공식 폴더에는 쓰지 않았고 링크 후 캐시 지문을 재대조했다.

| 표적 | 결과 |
| --- | --- |
| `prepared_overlap_body_and_caption_keep_origins_after_repeated_hwp_save` | 종료 0. 원래 두 HWP SHA256을 확인하고, 두 차례씩 저장한 사본 4개가 입력과 바이트 일치. 본문 15줄과 7줄의 원시 index·vpos·UTF-16 시작·연속 텍스트, 두 표 프레임, 캡션 주소와 원점 일치. |
| `captioned_multiline_tail_and_signed_second_table_offset_survive_hwp_encoding` | 종료 0. +1000/-1000 HWPUNIT에서 두 번째 표 Y 247.33/238.23 DIP, 캡션 Y 292.85/283.75 DIP, 후속 본문 7줄 보존. |
| `combined_hwp_overlap_file_saves_preserve_caption_offset_and_undo` | 종료 0. 두 부호의 일반 저장과 다른 이름 저장·재열기, 기존 캡션 직접 편집 거절, 한 Undo 뒤 입력 바이트 복원. 편집 사본 SHA256이 이전 근거와 일치. |
| `page_crossing_overlap_with_metadata_loss_keeps_the_source_and_existing_target` | 종료 0. HWP 변환 손실 및 기존 대상 덮어쓰기 거절, 미생성 출력·원본·기존 대상 보존 및 HWPX 재시도 성공. |
| `prepared_overlap_caret_tracks_saved_utf16_rows` | 종료 0. 두 번 저장한 네 사본에서 공개 앱 caret_rect의 15줄·7줄 쪽 번호, scalar·UTF-16 시작, XY 일치. |

Windows GNU Rust 1.93.1 `rustc --test` 소형 하니스 4개를 독립 링크했다. 전용 `build/g105-257`의 `run.ps1`, `resume.ps1`, `protection.ps1`, `caret.ps1` 및 `prepared.log`, `signed.log`, `storage.log`, `rejected.log`, `caret-rows.log`에 실제 명령과 출력이 있다. 다른 컴파일이 보인 동안 보류했다. 보호 하니스 최초 직접 링크에서 누락한 serde와 png를 추가한 뒤 종료 0으로 재검증했다.

기존 지원 경계의 결손이 재현되지 않아 래퍼·엔진 패치·제품 소스를 변경하지 않았다. 이번 회차의 새 Win32 Shell 대화상자, Redo, 독립 한글 재저장 및 옛 캐시 범위는 미실행이다.
