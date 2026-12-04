# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,022 | 8,495 | 0.8266× | 0.82× | ✅ |
| timer | 206,029 | 328,430 | 0.6273× | 0.63× | ✅ |
| app | 130,580 | 141,651 | 0.9218× | 0.92× | ✅ |
| http2 | 19,944 | 21,365 | 0.9335× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,055 | 33,468 | 0.9877× | 0.98× | ✅ |
| mysql | 50,847 | 52,168 | 0.9747× | 0.97× | ✅ |
| http-client | 35,615 | 37,702 | 0.9446× | 0.93× | ✅ |
| gzip | 194,473 | 197,424 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,151 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9740× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,362 | 0.5082× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,549 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,873 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,101 | 105,219 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,027 | 17,788 | 0.9010× | 0.89× | ✅ |
| http2-concurrent | 358,384 | 419,411 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 84,923 | 159,938 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,356 | 17,334 | 0.6551× | 0.65× | ✅ |
| upload | 417,608 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,285 | 64,795 | 0.5137× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,378 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,536 | 88,008 | 0.9606× | 0.96× | ✅ |
| dns | 231,037 | 234,578 | 0.9849× | 0.99× | ✅ |
| file | 110,153 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
