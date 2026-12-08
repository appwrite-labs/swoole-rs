# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bacfab` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,792 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,754 | 0.9111× | 0.91× | ✅ |
| json | 22,280 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,637 | 18,351 | 0.9066× | 0.91× | ✅ |
| websocket | 7,021 | 8,505 | 0.8255× | 0.82× | ✅ |
| timer | 206,025 | 327,591 | 0.6289× | 0.63× | ✅ |
| app | 130,407 | 141,577 | 0.9211× | 0.92× | ✅ |
| http2 | 19,941 | 21,351 | 0.9340× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,006 | 33,414 | 0.9878× | 0.98× | ✅ |
| mysql | 50,755 | 52,074 | 0.9747× | 0.97× | ✅ |
| http-client | 35,599 | 37,707 | 0.9441× | 0.93× | ✅ |
| gzip | 194,460 | 197,420 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,592 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,362 | 0.5082× | 0.5× | ✅ |
| udp | 7,722 | 8,113 | 0.9518× | 0.95× | ✅ |
| connect | 18,554 | 20,528 | 0.9038× | 0.89× | ✅ |
| https | 106,865 | 109,319 | 0.9776× | 0.98× | ✅ |
| wss | 102,110 | 105,227 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,700 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,023 | 17,793 | 0.9005× | 0.89× | ✅ |
| http2-concurrent | 358,975 | 419,445 | 0.8558× | 0.85× | ✅ |
| websocket-64k | 84,920 | 159,950 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,356 | 17,340 | 0.6549× | 0.65× | ✅ |
| upload | 417,537 | 1,260,596 | 0.3312× | 0.34× | ✅ |
| static | 33,285 | 64,804 | 0.5136× | 0.52× | ✅ |
| client | 19,032 | 20,468 | 0.9298× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,283 | 25,376 | 0.9175× | 0.92× | ✅ |
| sqlite | 23,883 | 25,891 | 0.9224× | 0.92× | ✅ |
| curl | 84,407 | 87,850 | 0.9608× | 0.96× | ✅ |
| dns | 231,486 | 234,487 | 0.9872× | 0.99× | ✅ |
| file | 110,151 | 139,665 | 0.7887× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
