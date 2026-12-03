# retch

> Fast, feature-rich system information fetcher written in Rust.
> More information: <https://github.com/l1a/retch>.

- Display system information using the default mode:

`retch`

- Display a compact or expanded output preset:

`retch --mode {{short|standard|long|full}}`

- Output selected fields as JSON (or omit fields with `--exclude-fields`):

`retch --json --fields {{os,cpu,memory}}`

- Watch live metrics while staying offline and redacting private fields:

`retch --long --offline --private --watch {{2}}`

- Display system information with a specific logo and placement:

`retch --logo {{logo_name}} --logo-position {{right|left|top}}`

- Display system information with a specific theme and percentage progress bars:

`retch --theme {{theme_name}} --bars`

- List all supported field names and their default modes:

`retch --list-fields`

- Write the default configuration to a file:

`retch --write-config {{path/to/config.toml}}`
