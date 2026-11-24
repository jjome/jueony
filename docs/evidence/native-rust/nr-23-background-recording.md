# G088 구역 단색 배경 기록

기준은 1b357d40이다. 본문 구역에서 업무 반복 치환 정의를 선택한 뒤 구역 단색 배경 기록을 실행한다. RGB 값을 입력하거나 비워서 배경을 지우고, 대상 구역 및 전후 색상을 승인한다. 이 명령은 구역 전체에 적용하는 기존 단색 포트를 사용한다. 홀수·짝수 전용 배경이나 바탕쪽 문구는 이 레시피의 대상 범위 밖이다.

기록 재실행은 같은 업무에서 해당 이름의 기록을 읽고 이전 색과 구역 번호가 일치하는지 확인한다. 승인 토큰은 편집기·문서·리비전을 검증한다. 승인 취소 또는 변경 전 문맥 불일치 시 편집 이력은 그대로다. 편집 성공은 한 번의 Undo로 되돌릴 수 있다. 기록 저장에 실패하면 적용한 편집이 남아 있음을 알린다. 새 명령이 포함된 기록은 스키마 5를 사용하고 기존 스키마 1–4는 계속 읽는다.

## Windows 표적

```powershell
$out = 'build/rhwp-wrap/nr23-g088'
& "$out/window-final-tests.exe" nr23_win32 --include-ignored --test-threads=1
& "$out/window-final-tests.exe" solid_background_menu_preserves_master_and_neighbor_in_both_formats --include-ignored --test-threads=1
& "$out/library-tests.exe" nr23_
```

격리 Win32 표적은 합성 HWP·HWPX에서 실제 목록 선택과 검토 모달, 승인 취소, 오래된 승인·다른 구역·다른 초기 색의 재생 거절, 별도 임시 업무 격리, 기록 재열기, Undo, 사본 저장·재열기 및 원본 SHA-256을 대조한다. 기존 배경 메뉴는 바탕쪽과 이웃 구역의 보존을 검사한다. 하나의 새 업무 메뉴 호출로 전체 절차를 자동화하는 종단간 검사는 포함하지 않았다. 기관 프로필과 설치 패키지도 실행하지 않았다. 로그는 desktop-final.log와 library.log에 있다.
Windows GNU 빌드와 격리 Win32 표적 2개, NR-23 라이브러리 표적 6개가 통과했다.

## 772b1103 업무 메뉴 종단간 검수

ff73356a의 제품 경로를 유지했다. 실제 업무 메뉴를 호출하고 목록에서 구역 배경 기록 또는 재생을 선택한다. 색 입력, 검토 취소 및 승인, 기록 저장·재선택, 이미 변경된 색과 다른 구역의 재생 거절을 합성 업무 프로필로 확인한다. HWP와 HWPX에서 결과 사본 재열기, 이웃 구역 배경, 한 번의 Undo 및 원본 SHA-256을 대조한다. 스키마 1로 저장했던 같은 업무의 본문 기록도 배경 기록 추가 후 다시 읽는다.

```powershell
$out = 'build/rhwp-wrap/nr23-g088-e2e'
& "$out/window-tests.exe" native_background_recording_menu_round_trip --include-ignored --test-threads=1
& "$out/window-tests.exe" native_business_form_menu_saves_only_approved_new_paths --include-ignored --test-threads=1
& "$out/wrapper-tests.exe" solid_recording_port_refuses_gradient_and_image_without_changing_bytes
```

그래디언트·그림 채우기 거절은 엔진 경계 시험에서 두 형식으로 확인한다. 그림 채우기 레코드를 사용하며 그림 렌더링은 검사 범위 밖이다. 실제 사용자 프로필, 한컴 한글 및 설치 패키지는 실행하지 않았다. 로그는 같은 디렉터리의 desktop-final.log와 wrapper.log다.
Windows GNU 표적 3개가 모두 통과했다.
