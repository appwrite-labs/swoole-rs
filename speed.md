# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `33cf2a7` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8877× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 7,018 | 8,495 | 0.8261× | 0.82× | ✅ |
| timer | 206,647 | 329,710 | 0.6268× | 0.63× | ✅ |
| app | 130,550 | 141,383 | 0.9234× | 0.92× | ✅ |
| http2 | 19,950 | 21,369 | 0.9336× | 0.92× | ✅ |
| table | 224,182 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,627 | 0.9074× | 0.9× | ✅ |
| task | 33,055 | 33,464 | 0.9878× | 0.98× | ✅ |
| mysql | 50,851 | 52,164 | 0.9748× | 0.97× | ✅ |
| http-client | 35,603 | 37,699 | 0.9444× | 0.93× | ✅ |
| gzip | 194,473 | 197,424 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,362 | 0.5082× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,836 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 360,800 | 422,459 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,957 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,410 | 0.6552× | 0.65× | ✅ |
| upload | 417,663 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,411 | 64,921 | 0.5146× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,230 | 21,776 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,317 | 25,377 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,311 | 87,831 | 0.9599× | 0.96× | ✅ |
| dns | 231,249 | 234,424 | 0.9865× | 0.99× | ✅ |
| file | 110,155 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
