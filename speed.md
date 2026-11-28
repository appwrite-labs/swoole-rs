# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `341aeae` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,210 | 0.9019× | 0.91× | ✅ |
| echo-1k | 16,758 | 18,165 | 0.9225× | 0.92× | ✅ |
| json | 22,047 | 23,174 | 0.9514× | 0.95× | ✅ |
| service-health | 16,305 | 17,786 | 0.9167× | 0.92× | ✅ |
| websocket | 6,736 | 8,189 | 0.8226× | 0.81× | ✅ |
| timer | 202,166 | 313,761 | 0.6443× | 0.65× | ✅ |
| app | 127,557 | 135,903 | 0.9386× | 0.93× | ✅ |
| http2 | 19,169 | 20,500 | 0.9351× | 0.92× | ✅ |
| table | 194,277 | 201,885 | 0.9623× | 0.96× | ✅ |
| channel | 137,023 | 155,726 | 0.8799× | 0.88× | ✅ |
| task | 32,076 | 33,268 | 0.9642× | 0.96× | ✅ |
| mysql | 50,290 | 51,085 | 0.9844× | 0.97× | ✅ |
| http-client | 33,657 | 35,796 | 0.9402× | 0.93× | ✅ |
| gzip | 194,290 | 197,099 | 0.9858× | 0.99× | ✅ |
| websocket-deflate | 180,025 | 181,573 | 0.9915× | 0.99× | ✅ |
| tcp-length | 4,662 | 4,763 | 0.9788× | 0.96× | ✅ |
| tcp-eof | 5,067 | 10,231 | 0.4952× | 0.5× | ✅ |
| udp | 7,616 | 7,987 | 0.9536× | 0.95× | ✅ |
| connect | 17,494 | 18,730 | 0.9340× | 0.93× | ✅ |
| https | 106,288 | 108,813 | 0.9768× | 0.98× | ✅ |
| wss | 101,570 | 104,800 | 0.9692× | 0.97× | ✅ |
| atomic | 50,423 | 51,285 | 0.9832× | 0.97× | ✅ |
| process-mode | 15,404 | 17,028 | 0.9046× | 0.89× | ✅ |
| http2-concurrent | 366,899 | 409,053 | 0.8969× | 0.89× | ✅ |
| websocket-64k | 90,033 | 159,691 | 0.5638× | 0.57× | ✅ |
| websocket-fragmented | 11,963 | 16,368 | 0.7309× | 0.72× | ✅ |
| upload | 418,910 | 1,322,425 | 0.3168× | 0.32× | ✅ |
| static | 25,352 | 40,999 | 0.6183× | 0.62× | ✅ |
| client | 18,599 | 19,730 | 0.9427× | 0.93× | ✅ |
| socket | 19,835 | 21,042 | 0.9427× | 0.93× | ✅ |
| pgsql | 22,885 | 24,664 | 0.9279× | 0.92× | ✅ |
| sqlite | 23,478 | 25,264 | 0.9293× | 0.93× | ✅ |
| curl | 86,082 | 90,415 | 0.9521× | 0.95× | ✅ |
| dns | 230,392 | 232,660 | 0.9903× | 0.99× | ✅ |
| file | 108,880 | 131,297 | 0.8293× | 0.83× | ✅ |

Geometric mean 0.8536×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
