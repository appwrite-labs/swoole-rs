# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `5258651` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,796 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9108× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,495 | 0.8261× | 0.82× | ✅ |
| timer | 206,426 | 328,855 | 0.6277× | 0.63× | ✅ |
| app | 130,626 | 141,752 | 0.9215× | 0.92× | ✅ |
| http2 | 19,948 | 21,365 | 0.9337× | 0.92× | ✅ |
| table | 224,179 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,055 | 33,464 | 0.9878× | 0.98× | ✅ |
| mysql | 50,847 | 52,164 | 0.9748× | 0.97× | ✅ |
| http-client | 35,606 | 37,702 | 0.9444× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,592 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,925 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,362 | 0.5082× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,900 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,120 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,822 | 0.9004× | 0.89× | ✅ |
| http2-concurrent | 360,663 | 422,451 | 0.8537× | 0.85× | ✅ |
| websocket-64k | 84,961 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,413 | 0.6551× | 0.65× | ✅ |
| upload | 417,645 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,306 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,030 | 20,465 | 0.9298× | 0.93× | ✅ |
| socket | 20,230 | 21,776 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,319 | 25,377 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 87,835 | 0.9605× | 0.96× | ✅ |
| dns | 231,273 | 234,501 | 0.9862× | 0.99× | ✅ |
| file | 110,160 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
