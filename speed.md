# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,739 | 0.8863× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,705 | 0.9114× | 0.91× | ✅ |
| json | 22,213 | 23,617 | 0.9406× | 0.95× | ✅ |
| service-health | 16,574 | 18,372 | 0.9021× | 0.91× | ✅ |
| websocket | 7,039 | 8,487 | 0.8295× | 0.82× | ✅ |
| timer | 206,394 | 274,542 | 0.7518× | 0.75185× | ✅ |
| app | 130,176 | 139,551 | 0.9328× | 0.92× | ✅ |
| http2 | 19,307 | 21,462 | 0.8996× | 0.92× | ✅ |
| table | 222,521 | 245,934 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,355 | 0.9892× | 0.98× | ✅ |
| mysql | 50,865 | 51,614 | 0.9855× | 0.97× | ✅ |
| http-client | 34,712 | 37,446 | 0.9270× | 0.9355× | ✅ |
| gzip | 194,712 | 197,579 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,390 | 0.9134× | 0.89714× | ✅ |
| https | 106,814 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,153 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,018 | 16,806 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 362,644 | 426,763 | 0.8498× | 0.85× | ✅ |
| websocket-64k | 84,993 | 159,959 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,776 | 0.6603× | 0.67314× | ✅ |
| upload | 417,451 | 1,260,384 | 0.3312× | 0.34× | ✅ |
| static | 33,358 | 64,489 | 0.5173× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9420× | 0.93× | ✅ |
| socket | 20,222 | 21,503 | 0.9404× | 0.93× | ✅ |
| pgsql | 23,442 | 26,652 | 0.8796× | 0.92× | ✅ |
| sqlite | 23,837 | 25,913 | 0.9199× | 0.92× | ✅ |
| curl | 84,219 | 87,644 | 0.9609× | 0.96× | ✅ |
| dns | 231,650 | 233,743 | 0.9910× | 0.99× | ✅ |
| file | 103,828 | 129,433 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
