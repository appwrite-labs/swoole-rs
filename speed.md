# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,618 | 0.9403× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,490 | 0.8287× | 0.82× | ✅ |
| timer | 206,278 | 274,548 | 0.7513× | 0.75185× | ✅ |
| app | 130,228 | 139,500 | 0.9335× | 0.92× | ✅ |
| http2 | 19,298 | 21,463 | 0.8991× | 0.92× | ✅ |
| table | 223,481 | 245,931 | 0.9087× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,854 | 51,610 | 0.9854× | 0.97× | ✅ |
| http-client | 34,706 | 37,453 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,017 | 16,802 | 0.9533× | 0.94295× | ✅ |
| http2-concurrent | 363,084 | 426,768 | 0.8508× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,470 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,595 | 64,727 | 0.5190× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,383 | 26,637 | 0.8778× | 0.92× | ✅ |
| sqlite | 23,779 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,377 | 87,783 | 0.9612× | 0.96× | ✅ |
| dns | 231,273 | 233,599 | 0.9900× | 0.99× | ✅ |
| file | 103,924 | 129,519 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8454×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
