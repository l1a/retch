# retch

> A fast, feature-rich system information fetcher.
> More information: <https://github.com/l1a/retch>.

- Display system information with default settings:

`retch`

- Display system information in short format:

`retch --short`

- Display system information in long format (diagnostics, thermals, network detail):

`retch --long`

- Display all fields including theme, weather, and slow queries:

`retch --full`

- Output selected or filtered fields as JSON (use `--exclude-fields` to omit fields):

`retch --short --json --fields {{os,cpu,memory}}`

- Redact identifying details offline or watch live metrics every 2 seconds:

`retch --long --offline --private --watch {{2}}`

- Display system information with a specific distribution logo:

`retch --logo {{distribution_name}}`

- Display system information using a specific theme:

`retch --theme {{theme_name}}`

- Display progress bars with a custom logo file positioned on the left:

`retch --bars --logo-path {{path/to/logo.png}} --logo-position {{left}}`

- Display weather for a specific location (use `--weather-unit celsius` for Celsius):

`retch --full --weather-location {{city_name|zip_code|lat,lon}}`

- Print the default configuration to `stdout`:

`retch --generate-config`

- Write the default configuration to a file:

`retch --write-config {{path/to/config.toml}}`
