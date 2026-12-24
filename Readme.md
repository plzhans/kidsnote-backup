# Kidsnote backup

키즈노트 백업 프로그램
- 알림장 이미지를 다운로드 받습니다.
- 알림장 텍스트를 이미지로 변환해서 일괄 다운로드 받습니다.

## help otpions

```
knbackup login --help

Usage: knbackup login [OPTIONS]

Options:
  -c, --client_id <Client id>          Client ID [env: KNB_CLIENT_ID=]
      --debug                          
  -u, --user <User ID>                 UserID of the Account to greet [env: KNB_USER_ID=]
  -p, --pass <User Password>           Password of the Account to greet [env: KNB_USER_PASS=]
  -r, --refresh-token <REFRESH_TOKEN>  RefreshToken of the Account to greet
      --config <Config File Path>      [default: ~/.knbackup/config.toml]
  -h, --help                           Print help
```

```
knbackup download --help

Usage: knbackup download [OPTIONS]

Options:
  -c, --client_id <Client id>          Client ID [env: KNB_CLIENT_ID=]
      --debug                          
  -u, --user <User ID>                 UserID of the Account to greet [env: KNB_USER_ID=]
  -p, --pass <User Password>           Password of the Account to greet [env: KNB_USER_PASS=]
  -r, --refresh-token <REFRESH_TOKEN>  RefreshToken of the Account to greet
      --config <Config File Path>      [default: ~/.knbackup/config.toml]
      --date-start <Start Date>        Backup start date
      --date-end <End Date>            Backup end date
  -o, --output-path <Output Path>      [default: ./output]
  -t, --test                           
      --retag                          이미 받은 사진에도 태그(XMP 키워드, 설명)를 다시 넣는다. 기존 사진 정리용
  -h, --help                           Print help
```

### 사진 태그

- 받은 JPEG 사진에 XMP 태그를 넣는다. Synology Photos 등에서 태그와 설명으로 보인다.
  - 키워드: `키즈노트`, `알림장`, 아이 이름, 반 이름, 원 이름, `<연도>년`
  - 설명: `2026년 12월 4일 알림장 · <반 이름>` (작성자, 교사 이름은 개인정보라 넣지 않는다)
- 원본 EXIF(촬영 기종, 촬영 시각, GPS 위치)는 그대로 둔다. 파일에 이미 XMP가 있으면 지우지 않고 우리 블록만 넣는다.
- 받는 중에는 `<파일>.part`에 쓰고 다 받은 뒤 이름을 바꾼다. 최종 파일이 있으면 건너뛴다 (태그를 넣으면 크기가 바뀌므로 크기는 비교하지 않는다).
- 기존 사진 정리: `knbackup download --retag -o <경로>` (기간을 안 주면 전체)

## 릴리스 파일

| 플랫폼 | 파일 | 요구 사항 |
|---|---|---|
| Linux x86_64 | `knbackup_release_<버전>_linux_x86_64.tar.gz` | glibc 2.39 이상, OpenSSL 3 (Ubuntu 24.04 빌드) |
| Linux x86_64 (glibc 2.36) | `knbackup_release_<버전>_linux_x86_64_glibc2.36.tar.gz` | glibc 2.36 이상, OpenSSL 3 (Debian 12 빌드). glibc가 오래된 시스템용 |
| Windows x86_64 | `knbackup_release_<버전>_windows64.zip` | Windows 64bit |

## Example

### Login

- 최초 로그인하면 로그인 정보를 --config 경로에 저장합니다.
- 기본값은 ~/.knbackup/config.toml 입니다.

password Login 
```
knbackup login -u user_id -p password
```

refresh token login
```
knbackup login -r refresh_token
```

### Download

- login 옵션을 사용하지 않는 경우 --config 의 로그인 정보를 사용합니다.
- 다운로드 받은 파일은 --output 경로에 생섭됩니다.
  - 기본값은 ./output 입니다.
  - ex) /[2023] 키즈노트어린이집 홍길동/[2023-01] 키즈노트어린이집/키즈노트어린이집_알림장_20230101_홍길동_xxx.jpg

login 되어 있는 경우 (로그인 매개변수 생략 가능)
```
knbackup download
```

password login 후 download
```
knbackup download -u user_id -p password
```

refresh_token login 후 download
```
knbackup download -r refresh_token
```

## Build
```
cargo build --release
```

## 해야할 것들
- 알림장의 텍스트에 댓글 텍스트 추가하기
- 알림장의 첨부 비디오 다운로드 받기
- access_token 만료 되었을 경우 refresh 하기