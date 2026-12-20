# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,618 | 0.9405× | 0.95× | ✅ |
| service-health | 16,580 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8287× | 0.82× | ✅ |
| timer | 206,293 | 274,523 | 0.7515× | 0.75185× | ✅ |
| app | 130,152 | 139,574 | 0.9325× | 0.92× | ✅ |
| http2 | 19,298 | 21,460 | 0.8993× | 0.92× | ✅ |
| table | 223,476 | 245,931 | 0.9087× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,860 | 51,613 | 0.9854× | 0.97× | ✅ |
| http-client | 34,700 | 37,452 | 0.9265× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,823 | 109,076 | 0.9794× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,018 | 16,799 | 0.9535× | 0.94295× | ✅ |
| http2-concurrent | 363,475 | 426,768 | 0.8517× | 0.85× | ✅ |
| websocket-64k | 84,987 | 159,951 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,402 | 0.3312× | 0.34× | ✅ |
| static | 33,490 | 64,622 | 0.5182× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,374 | 26,643 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,781 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,181 | 87,643 | 0.9605× | 0.96× | ✅ |
| dns | 231,048 | 234,028 | 0.9873× | 0.99× | ✅ |
| file | 103,931 | 129,517 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
