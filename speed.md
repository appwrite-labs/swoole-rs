# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `25cb956` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,579 | 18,369 | 0.9026× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8288× | 0.82× | ✅ |
| timer | 206,302 | 274,500 | 0.7516× | 0.75185× | ✅ |
| app | 130,182 | 139,587 | 0.9326× | 0.92× | ✅ |
| http2 | 19,299 | 21,459 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,355 | 0.9892× | 0.98× | ✅ |
| mysql | 50,860 | 51,604 | 0.9856× | 0.97× | ✅ |
| http-client | 34,701 | 37,452 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,153 | 105,060 | 0.9723× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,018 | 16,790 | 0.9540× | 0.94295× | ✅ |
| http2-concurrent | 363,320 | 426,575 | 0.8517× | 0.85× | ✅ |
| websocket-64k | 84,987 | 159,956 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,765 | 0.6610× | 0.67314× | ✅ |
| upload | 417,474 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,500 | 64,640 | 0.5182× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,216 | 21,493 | 0.9406× | 0.93× | ✅ |
| pgsql | 23,390 | 26,651 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,321 | 87,722 | 0.9612× | 0.96× | ✅ |
| dns | 231,535 | 233,677 | 0.9908× | 0.99× | ✅ |
| file | 103,938 | 129,529 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
