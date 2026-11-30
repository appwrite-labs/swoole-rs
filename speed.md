# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `c561a74` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,971 | 15,834 | 0.8823× | 0.89× | ✅ |
| echo-1k | 17,025 | 18,801 | 0.9055× | 0.91× | ✅ |
| json | 22,277 | 23,742 | 0.9383× | 0.95× | ✅ |
| service-health | 16,562 | 18,392 | 0.9005× | 0.91× | ✅ |
| websocket | 6,906 | 8,534 | 0.8092× | 0.81× | ✅ |
| timer | 205,914 | 328,274 | 0.6273× | 0.63× | ✅ |
| app | 130,368 | 141,919 | 0.9186× | 0.92× | ✅ |
| http2 | 19,852 | 21,404 | 0.9275× | 0.92× | ✅ |
| table | 224,053 | 247,193 | 0.9064× | 0.91× | ✅ |
| channel | 92,095 | 101,704 | 0.9055× | 0.9× | ✅ |
| task | 32,990 | 33,567 | 0.9828× | 0.98× | ✅ |
| mysql | 50,825 | 52,420 | 0.9696× | 0.97× | ✅ |
| http-client | 35,470 | 37,752 | 0.9396× | 0.93× | ✅ |
| gzip | 194,537 | 197,700 | 0.9840× | 0.99× | ✅ |
| websocket-deflate | 180,069 | 181,816 | 0.9904× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,984 | 0.9661× | 0.96× | ✅ |
| tcp-eof | 5,264 | 10,427 | 0.5048× | 0.5× | ✅ |
| udp | 7,739 | 8,176 | 0.9466× | 0.95× | ✅ |
| connect | 18,307 | 20,636 | 0.8871× | 0.89× | ✅ |
| https | 106,646 | 109,409 | 0.9747× | 0.98× | ✅ |
| wss | 101,844 | 105,278 | 0.9674× | 0.97× | ✅ |
| atomic | 51,076 | 51,748 | 0.9870× | 0.98× | ✅ |
| process-mode | 15,900 | 17,881 | 0.8892× | 0.89× | ✅ |
| http2-concurrent | 358,347 | 423,084 | 0.8470× | 0.85× | ✅ |
| websocket-64k | 90,241 | 160,038 | 0.5639× | 0.57× | ✅ |
| websocket-fragmented | 12,164 | 17,447 | 0.6972× | 0.7× | ✅ |
| upload | 417,163 | 1,260,789 | 0.3309× | 0.34× | ✅ |
| static | 33,119 | 64,768 | 0.5113× | 0.52× | ✅ |
| client | 18,942 | 20,508 | 0.9236× | 0.93× | ✅ |
| socket | 20,152 | 21,815 | 0.9238× | 0.93× | ✅ |
| pgsql | 23,250 | 25,377 | 0.9162× | 0.92× | ✅ |
| sqlite | 23,815 | 25,925 | 0.9186× | 0.92× | ✅ |
| curl | 84,375 | 87,840 | 0.9606× | 0.97× | ✅ |
| dns | 231,039 | 235,023 | 0.9830× | 0.99× | ✅ |
| file | 109,661 | 139,966 | 0.7835× | 0.79× | ✅ |

Geometric mean 0.8387×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
