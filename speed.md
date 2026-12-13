# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,212 | 23,606 | 0.9410× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,264 | 274,539 | 0.7513× | 0.75185× | ✅ |
| app | 130,143 | 139,498 | 0.9329× | 0.92× | ✅ |
| http2 | 19,300 | 21,456 | 0.8995× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,355 | 0.9893× | 0.98× | ✅ |
| mysql | 50,857 | 51,609 | 0.9854× | 0.97× | ✅ |
| http-client | 34,752 | 37,442 | 0.9282× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,154 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,012 | 16,797 | 0.9533× | 0.94295× | ✅ |
| http2-concurrent | 363,566 | 426,575 | 0.8523× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,781 | 0.6601× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,390 | 0.3312× | 0.34× | ✅ |
| static | 33,387 | 64,527 | 0.5174× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,382 | 26,650 | 0.8774× | 0.92× | ✅ |
| sqlite | 23,780 | 25,857 | 0.9197× | 0.92× | ✅ |
| curl | 84,281 | 87,707 | 0.9609× | 0.96× | ✅ |
| dns | 231,213 | 233,632 | 0.9896× | 0.99× | ✅ |
| file | 103,841 | 129,437 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
