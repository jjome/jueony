# NR-25 AMD 디스플레이의 Windows 첫 프레임

187자 경로에서 107차 실행 파일을 직접 디버깅해 종료 위치를 확인했다. 동기 첫 프레임의 HWND 렌더 타깃이 `CreateHwndRenderTarget`에서 D3D11 장치를 생성했고 AMD 드라이버 모듈에서 `0xC0000409`로 중단됐다. 같은 조건의 소형 Direct2D 대조에서는 기본 타깃으로 세 번 재현했고 소프트웨어 타깃은 세 번 정상 종료했다. [직접 스택과 소형 대조](nr-26-batch107-startup.md) · [앱 소프트웨어 타깃 대조](nr-26-batch109-software-first-frame.md)

현재 연결된 Display PnP 장치에 PCI 공급업체 `VEN_1002`가 있을 때 편집기의 HWND 렌더 타깃을 소프트웨어로 생성한다. 조회는 D3D 장치를 만들기 전에 Windows Configuration Manager에서 읽고 렌더러가 선택값을 보관한다. 타깃 재생성도 같은 선택을 사용한다. AMD가 없거나 장치 목록을 읽지 못하면 Direct2D 기본값을 사용한다. 시험한 격리 토큰에서는 Display 장치 1개가 AMD로 확인됐다. EXE 경로 길이는 판별에 사용하지 않는다. [Windows 장치 목록 API](https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_get_device_id_listw) · [Direct2D 타깃 유형](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/ne-d2d1-d2d1_render_target_type)

## Windows 제품 실행

정규 258 `bc7528ec27af3a28`과 동결 소스 `2a3b216bc319264df7046755531da2e32aed384f`를 사용했다. Windows GNU 최적화 release를 locked/offline, jobs 1로 빌드했다. 엔진, 래퍼, 제품 EXE 모두 해당 소스 경로에서 빌드됐다. 소프트웨어 모드와 시작 위치를 출력하는 진단 표식을 포함하지 않은 제품 소스다. 통합한 앱과 엔진 패치의 바이트가 이 동결 소스와 일치했다.

| 실행 경로 | 빈 시작 | 합성 HWP | 합성 HWPX 다시 그리기 |
| --- | --- | --- | --- |
| 143자 | 6/6 | 6/6 | 2/2 |
| 187자 | 6/6 | 6/6 | 2/2 |

빈 시작과 HWP 24회에서 예상 제목, 창 화면 샘플, 정상 닫기 요청과 종료 0을 확인했다. HWPX 네 번은 예상 제목, 갱신 영역 무효화 후 동기 다시 그리기 응답과 갱신 영역 소진, 정상 닫기와 종료 0을 확인했다. 시험 시간 초과는 없었다. 합성 문서와 동일한 동반 파일을 사용한 격리 시험 결과다. 다른 GPU에서의 성능과 혼합 GPU에서의 장시간 편집 성능은 측정하지 않았다.

원시와 최적화 제품 실행 파일은 `build/nr26/preserved-batch110-product`에 보존했다.

| 증거 | SHA-256 |
| --- | --- |
| 무계측 제품 EXE | `fdc189c9d19c14c978ce40ef4532239eae0543e515a3c8872307dda6cb48867c` |
| 24회 제품 시작 결과 | `c317100e64494e09aa79c4f2d1de85421b33d969d3e319788329afb5a2df866c` |
| 4회 HWPX 다시 그리기 결과 | `5de3a58e47f03ffb8835cc64601256d283e77e9fb9614c12ffa7c0eda4a8ab2d` |
| 86개 원시 검토 목록 | `a9643a4bd07acf4336b1e9609c9422d9b41898b0c6ec8749c33e490ae30837b7` |

## Windows 회귀 시험

같은 제품 코드에 판별 확인용 시험만 더한 소스로 지정 시험 9/9를 실행했다. AMD 판별 세 건, D2D 타깃 손실 뒤 재생성과 재도장, 첫 프레임 오류 뒤 재시작, 부분 창 초기화 정리, 탭 복원, Direct2D·UIA 창 확인, HWND 타깃 선택을 통과했다. 별도 폐기 프로필에서도 실제 `AMD_DISPLAY_PRESENT=true; HWND_TARGET_SOFTWARE=true`를 기록했다.

시험 소스 `27c99121d5b9e5698ce9cdaee859392efc2851d0`의 EXE SHA-256은 `35499c85f990ed78f63c2e058db2c5b1e41c91141da98a6e658fdf83e6779fac`이다. 지정 시험 결과 SHA-256은 `f7481fa70674606763953e1768b8905ead962033af7cf6f4dfd8482982807c49`다. `reviewed-tests.json`의 원시 55개 목록 SHA-256은 `5ba68905d0eac516c4af70c13aa5e1b47c07013a50e037677d90946e72f36c96`다.
