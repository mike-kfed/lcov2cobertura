# lcov2xml, cobertura_split

Executable to convert lcov info files to cobertura XML format.

A more performant standalone application replacing the Python based
[lcov-to-cobertura-xml](https://github.com/eriwen/lcov-to-cobertura-xml)

Contains two tools to help with CI/CD coverage, especially for GitLab. `lcov2xml` to convert and if needed
`cobertura_split` to chunk them into allowed sizes for GitLab artifacts.

You can avoid installing those tools, because conversion functionality is also integrated in
[cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) which might already covers your needs.

## Features

- Can demangle C++ names
- Can demangle rustc names
- Merges multiple lcov reports into one
- Can split big XML files into many smaller ones for GitLab attachment size limitation. Strategy: it generates 9.5MB big
  XML files, fitting as many packages as possible into each file
- Available on Docker hub:
  - [lcov2xml](https://hub.docker.com/r/mikekfed/lcov2xml)
  - [cobertura_split](https://hub.docker.com/r/mikekfed/cobertura_split)

## Usage

```bash
# install using cargo (also installs cobertura_split)
cargo install lcov2xml
# inspect usage
lcov2xml --help
# this would write file coverage.xml
lcov2xml lcov.info
# this splits an existing xml file into smaller ones
cobertura_split coverage.xml
```

## Docker build

One image per executable.

```bash
docker buildx build --tag lcov2xml -f lcov2xml.Dockerfile .
docker buildx build --tag cobertura_split -f cobertura_split.Dockerfile .
```

### Available command-line arguments

```text
convert LCOV info file to cobertura XML format

Usage: lcov2xml [OPTIONS] [FILES]...

Arguments:
  [FILES]...  LCOV input files, use single dash '-' argument to read from stdin

Options:
  -b, --base-dir <BASE_DIR>    Directory where source files are located [default: .]
  -o, --output <OUTPUT>        Path to store cobertura xml file [default: coverage.xml]
  -e, --excludes <EXCLUDES>    Comma-separated list of regexes of packages to exclude [default: ]
  -d, --demangle               Demangle function names
      --demangler <DEMANGLER>  Path to demangler tool, e.g. c++filt for C++, $rust = internal rustc demangler [default: $rust]
      --split-xml              splits XML file into 9.5MB big chunks for GitLab, attention keeps original file intact
  -h, --help                   Print help information
  -V, --version                Print version information
```

## Performance

Ran on an about 512KiB sized lcov.info file on macOS and measured the wall-clock time plus max RAM usage. Is faster in
gross runtime but more importantly uses an order of magnitude less RAM.

For the coverage.xml splitting tool input is a 100MB sized XML file. RAM usage is drastically reduced, so is runtime.

All times are measured after some warm-up runs to fill the disk cache, see [`bench/README.md`](bench/README.md).

|            | Python 3.15.3                | Rust 1.100.1           |
| ---------- | ---------------------------- | ---------------------- |
| what       | lcov-to-cobertura-xml v2.1.1 | lcov2cobertura v1.1.0  |
| runtime    | 0.408secs                    | 0.225sec               |
| memory     | 120.4MiB                     | 5.3MiB                 |
| _splitter_ |                              |                        |
| what       | split-by-package-int         | cobertura_split v1.1.0 |
| runtime    | 1.259secs                    | 0.149sec               |
| memory     | 22249.8MiB                   | 11.3MiB                |

More detailed host-info and results in [`bench/results.md`](bench/results.md).
