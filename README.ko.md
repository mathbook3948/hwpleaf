# hwpleaf

[![CI](https://github.com/mathbook3948/hwpleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/hwpleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/hwpleaf.svg)](https://crates.io/crates/hwpleaf)
[![Documentation](https://docs.rs/hwpleaf/badge.svg)](https://docs.rs/hwpleaf)
[![License](https://img.shields.io/crates/l/hwpleaf)](#라이선스)

[English](https://github.com/mathbook3948/hwpleaf/blob/main/README.md) | 한국어

HWP와 HWPX를 Markdown으로 바꾸는 순수 Rust 라이브러리입니다.

hwpleaf는 한컴오피스 문서에 무엇이 적혀 있고 어떤 구조인지 알아야 하는 프로그램을 위해 만들었습니다. 검색 인덱스나 언어 모델용 도구가 그런 예입니다. `.hwp`와 `.hwpx` 파일을 GitHub 테이블과 각주를 쓰는 CommonMark로 바꾸며, 제목, 번호 목록, 테이블, 링크를 그대로 살립니다. 같은 문서는 어느 형식으로 저장해도 같은 Markdown이 나옵니다. 문서를 렌더링하거나 편집하지는 않습니다. 함수 하나만 호출하면 되고, 의존하는 크레이트는 `quick-xml`과 `miniz_oxide` 둘뿐이며, unsafe 코드는 없습니다.

hwpxlib의 테스트 문서와, hwpleaf가 이를 변환한 Markdown을 손대지 않고 그대로 보여 드립니다.

<table>
<tr>
<th>입력 HWPX</th>
<th>hwpleaf 출력</th>
</tr>
<tr>
<td width="440" valign="top"><img src="https://raw.githubusercontent.com/mathbook3948/hwpleaf/main/.github/assets/showcase.png" alt="한컴오피스가 그린 ParaHead.hwpx의 첫 페이지. 글머리 기호 목록 두 개, 3.1과 4.1.2.1처럼 번호가 중첩된 번호 목록, 번호를 붙인 제목 개요가 있습니다" width="420"></td>
<td width="420" valign="top">

- 글머리1-1
- 글머리1-2
- 글머리2-1
- 글머리2-2
1. 번호1
2. 번호2
3. 번호3
   - 3.1. 번호3-1
   - 3.2. 번호3-2
4. 번호4
   - 4.1.1.1. 번호-4-1-1-1
   - 4.1.1.2. 번호-4-1-1-2
   - 4.1.2. 번호-4-1-2
     - 4.1.2.1. 번호-4-1-2-1

# 1. 개요1

## 가. 개요1-1

## 나. 개요1-2

## 다. 개요1-3

# 2. 개요2

## 가. 개요2-1

### 1) 개요2-1-1

</td>
</tr>
</table>

문서는 hwpxlib의 테스트 파일 [ParaHead.hwpx](https://github.com/neolord0/hwpxlib/blob/5c41a49b6af6/testFile/tool/textextractor/ParaHead.hwpx)이고, [Apache License 2.0](https://github.com/neolord0/hwpxlib/blob/5c41a49b6af6/license.txt)을 따릅니다. 그림은 한컴오피스가 파일 안에 저장해 둔 첫 페이지 미리보기라서, 한컴이 직접 그린 모습입니다. 파일과 이 예시를 다시 만드는 스크립트는 [.github/assets](https://github.com/mathbook3948/hwpleaf/tree/main/.github/assets)에 있습니다.

```sh
cargo add hwpleaf
```

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("report.hwpx")?;
    print!("{}", hwpleaf::to_markdown(&bytes)?);
    Ok(())
}
```

Rust 1.100 이상이 필요합니다. HWP 5.0인지 HWPX인지는 파일 앞부분의 바이트를 보고 알아서 구분합니다. 저장소를 클론했다면 `cargo run --example to_markdown -- report.hwp`로 파일 하나를 바로 변환해 볼 수 있습니다.

## 지원하는 것

- **텍스트와 구조:** 제목과 문단, 굵게, 기울임, 밑줄(`<u>`), 취소선, 위첨자와 아래첨자.
- **목록:** 한컴오피스가 계산한 `1.`, `가.`, `3.1.` 같은 번호를 그대로 쓰는 글머리 기호 목록과 번호 목록. 수준에 따라 중첩합니다.
- **테이블:** GitHub 테이블로 변환합니다. 병합된 셀은 한 번만 나오고, 테이블 안의 테이블은 `colspan`, `rowspan`을 쓴 인라인 HTML로 바꿉니다.
- **링크와 각주:** 하이퍼링크, 상호 참조, 책갈피 링크, 각주와 미주, 그리고 중첩 목록으로 바꾼 차례 항목.
- **페이지:** 문서가 두 페이지 이상이면 페이지가 시작되는 곳마다 `<!-- page 2 -->` 표시를 넣고, 그 페이지의 헤더와 푸터를 `<!-- header -->`, `<!-- footer -->` 주석 사이에 적습니다.
- **그 밖의 요소:** LaTeX로 바꾼 수식, 글상자, 루비 텍스트, 양식 컨트롤의 보이는 값, 대체 텍스트와 파일 안 경로로 표시한 그림.
- **배포용 문서**도 다른 HWP 5.0 문서처럼 읽습니다.

색, 폰트, 크기, 레이아웃은 일부러 뺍니다. 바탕쪽(마스터 페이지), 숨은 설명, 메모, 차트 텍스트, 글맵시도 넣지 않습니다. 변경 내용 추적은 읽지 않으므로, 추적을 켜고 삭제한 텍스트가 파일에 남아 있으면 Markdown에도 남습니다. 이미지 파일은 꺼내 주지 않고, Markdown에는 `BinData/image1.jpg`처럼 파일 안에서 그림이 놓인 경로만 적습니다. HWP 3.x 파일, 암호나 DRM으로 보호한 문서, 암호화한 HWPX 패키지는 오류로 처리합니다.

## 출처를 알 수 없는 파일

HWP와 HWPX 파일은 신뢰할 수 없는 입력으로 다룹니다. hwpleaf는 어떤 파일에서도 패닉하지 않게 만들었고, `Limits` 안에서만 읽습니다. 기본값은 스트림 하나가 압축을 푼 뒤 256 MiB, 모든 스트림을 합쳐 512 MiB, 읽으면서 만드는 데이터가 1 GiB, 컨트롤 중첩이 64단계입니다. 직접 정한 한도는 `Options`에 담아 `to_markdown_with`에 넘기면 됩니다.

```rust
use hwpleaf::{ErrorKind, Limits, Options};

fn convert(bytes: &[u8]) {
    let mut limits = Limits::default();
    limits.max_stream_bytes = 64 * 1024 * 1024;
    let options = Options::default().limits(limits);
    match hwpleaf::to_markdown_with(bytes, &options) {
        Ok(markdown) => print!("{markdown}"),
        Err(error) if error.kind() == ErrorKind::Unsupported => eprintln!("protected: {error}"),
        Err(error) => eprintln!("{error}"),
    }
}
```

실패하면 `Error`의 `ErrorKind`로 원인을 알 수 있습니다. `NotHwp`는 HWP 5.0 파일도 HWPX 패키지도 아닌 바이트이고, `Unsupported`는 암호, DRM, 암호화한 HWPX 패키지, HWP 3.x 파일입니다. `Damaged`는 모든 문서에 있어야 할 부분이 없거나 깨진 경우, `LimitExceeded`는 문서가 한도를 넘은 경우입니다. 본문 일부가 깨졌을 때는 실패하지 않고, 그 앞까지 읽은 텍스트를 돌려줍니다.

모든 변경은 hwplib, hwpxlib, hwp-rs 개발자가 직접 만든 테스트 문서 53개를 기대 Markdown이나 기대 오류와 비교해 검사합니다. 리더 코드가 바뀔 때마다, 그리고 매주 한 번 CI가 이 프로젝트들의 HWP와 HWPX 파일을 모두 읽어 패닉이나 시간 초과가 없는지 확인합니다. 자세한 내용은 [tests/corpus](https://github.com/mathbook3948/hwpleaf/tree/main/crates/hwpleaf/tests/corpus)를 참고하세요.

아직 초기 개발 단계라 1.0 전까지는 API가 바뀔 수 있습니다.

## 문서 형식 자료

hwpleaf는 한컴이 공개한 파일 형식 문서와 OWPML 표준(KS X 6101)을 보고 만들었습니다. 한컴의 HWP 5.0 문서는 이 문서를 참고해 만든 제품마다 다음 문장을 적으라고 요구합니다.

> 본 제품은 한글과컴퓨터의 ᄒᆞᆫ글 문서 파일(.hwp) 공개 문서를 참고하여 개발하였습니다.

## 기여

가장 큰 도움은 잘못 변환되는 HWP나 HWPX 파일을 첨부한 버그 제보입니다. 빌드와 테스트 방법은 [CONTRIBUTING.md](https://github.com/mathbook3948/hwpleaf/blob/main/.github/CONTRIBUTING.md)에 있습니다. 패닉이나 멈춤, 메모리 고갈을 일으키는 파일은 [SECURITY.md](https://github.com/mathbook3948/hwpleaf/blob/main/.github/SECURITY.md)에 적힌 대로 비공개로 알려 주세요. 변경 내역은 [CHANGELOG.md](https://github.com/mathbook3948/hwpleaf/blob/main/CHANGELOG.md)에 있습니다.

## 라이선스

다음 두 라이선스 중 원하는 쪽을 골라 쓸 수 있습니다.

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/hwpleaf/blob/main/LICENSE-APACHE) 또는 <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/hwpleaf/blob/main/LICENSE-MIT) 또는 <https://opensource.org/licenses/MIT>)

따로 밝히지 않는 한, 이 프로젝트에 넣으려고 보낸 기여는 Apache-2.0 라이선스의 정의에 따라 추가 조건 없이 위 두 라이선스로 제공됩니다.
