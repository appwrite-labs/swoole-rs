# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `331f121` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,217 | 23,609 | 0.9410× | 0.95× | ✅ |
| service-health | 16,585 | 18,372 | 0.9027× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8287× | 0.82× | ✅ |
| timer | 206,540 | 274,721 | 0.7518× | 0.75185× | ✅ |
| app | 130,178 | 139,525 | 0.9330× | 0.92× | ✅ |
| http2 | 19,300 | 21,458 | 0.8995× | 0.9× | ✅ |
| table | 221,698 | 245,931 | 0.9015× | 0.91× | ✅ |
| channel | 93,057 | 101,713 | 0.9149× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,854 | 51,613 | 0.9853× | 0.97× | ✅ |
| http-client | 34,727 | 37,451 | 0.9273× | 0.93× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,153 | 105,056 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,012 | 16,793 | 0.9535× | 0.94295× | ✅ |
| http2-concurrent | 363,694 | 426,575 | 0.8526× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,952 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6607× | 0.67× | ✅ |
| upload | 417,481 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,504 | 64,615 | 0.5185× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,216 | 21,497 | 0.9404× | 0.93× | ✅ |
| pgsql | 23,390 | 26,644 | 0.8779× | 0.88× | ✅ |
| sqlite | 23,787 | 25,848 | 0.9203× | 0.92× | ✅ |
| curl | 84,378 | 87,706 | 0.9621× | 0.96× | ✅ |
| dns | 230,765 | 233,868 | 0.9867× | 0.99× | ✅ |
| file | 103,940 | 129,517 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
