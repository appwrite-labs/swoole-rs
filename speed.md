# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,580 | 18,372 | 0.9025× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8288× | 0.82× | ✅ |
| timer | 206,276 | 274,525 | 0.7514× | 0.75185× | ✅ |
| app | 130,152 | 139,537 | 0.9327× | 0.92× | ✅ |
| http2 | 19,296 | 21,461 | 0.8991× | 0.92× | ✅ |
| table | 222,521 | 245,934 | 0.9048× | 0.91× | ✅ |
| channel | 93,052 | 101,713 | 0.9149× | 0.9× | ✅ |
| task | 32,994 | 33,355 | 0.9892× | 0.98× | ✅ |
| mysql | 50,860 | 51,606 | 0.9856× | 0.97× | ✅ |
| http-client | 34,747 | 37,447 | 0.9279× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,154 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,017 | 16,804 | 0.9532× | 0.94295× | ✅ |
| http2-concurrent | 362,853 | 426,768 | 0.8502× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,972 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,784 | 0.6602× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,311 | 64,451 | 0.5168× | 0.52× | ✅ |
| client | 19,016 | 20,190 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,391 | 26,652 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,629 | 87,703 | 0.9650× | 0.96× | ✅ |
| dns | 231,557 | 233,927 | 0.9899× | 0.99× | ✅ |
| file | 103,860 | 129,438 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
