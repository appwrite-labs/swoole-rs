# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,736 | 0.8869× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,705 | 0.9116× | 0.91× | ✅ |
| json | 22,213 | 23,617 | 0.9406× | 0.95× | ✅ |
| service-health | 16,579 | 18,369 | 0.9026× | 0.91× | ✅ |
| websocket | 7,039 | 8,490 | 0.8291× | 0.82× | ✅ |
| timer | 206,221 | 274,515 | 0.7512× | 0.75185× | ✅ |
| app | 130,168 | 139,516 | 0.9330× | 0.92× | ✅ |
| http2 | 19,301 | 21,458 | 0.8995× | 0.92× | ✅ |
| table | 223,033 | 245,931 | 0.9069× | 0.91× | ✅ |
| channel | 93,048 | 101,705 | 0.9149× | 0.9× | ✅ |
| task | 32,994 | 33,352 | 0.9893× | 0.98× | ✅ |
| mysql | 50,869 | 51,615 | 0.9855× | 0.97× | ✅ |
| http-client | 34,704 | 37,455 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,712 | 197,579 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,390 | 0.9132× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,801 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 363,093 | 426,768 | 0.8508× | 0.85× | ✅ |
| websocket-64k | 84,987 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,765 | 0.6610× | 0.67314× | ✅ |
| upload | 417,456 | 1,260,382 | 0.3312× | 0.34× | ✅ |
| static | 33,566 | 64,689 | 0.5189× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,502 | 0.9405× | 0.93× | ✅ |
| pgsql | 23,439 | 26,645 | 0.8797× | 0.92× | ✅ |
| sqlite | 23,839 | 25,908 | 0.9201× | 0.92× | ✅ |
| curl | 84,367 | 87,789 | 0.9610× | 0.96× | ✅ |
| dns | 231,408 | 234,074 | 0.9886× | 0.99× | ✅ |
| file | 103,942 | 129,518 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8454×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
