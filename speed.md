# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `cf3c635` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,795 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,499 | 0.8258× | 0.82× | ✅ |
| timer | 206,026 | 328,619 | 0.6269× | 0.63× | ✅ |
| app | 130,626 | 141,757 | 0.9215× | 0.92× | ✅ |
| http2 | 19,951 | 21,366 | 0.9338× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,056 | 33,464 | 0.9878× | 0.98× | ✅ |
| mysql | 50,839 | 52,168 | 0.9745× | 0.97× | ✅ |
| http-client | 35,607 | 37,698 | 0.9445× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,592 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,925 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,719 | 8,114 | 0.9513× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,233 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,051 | 17,839 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 360,760 | 422,463 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,004 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,662 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,306 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,033 | 20,469 | 0.9298× | 0.93× | ✅ |
| socket | 20,233 | 21,776 | 0.9291× | 0.93× | ✅ |
| pgsql | 23,320 | 25,380 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,932 | 0.9211× | 0.92× | ✅ |
| curl | 84,350 | 88,001 | 0.9585× | 0.96× | ✅ |
| dns | 231,068 | 234,356 | 0.9860× | 0.99× | ✅ |
| file | 110,163 | 140,318 | 0.7851× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
