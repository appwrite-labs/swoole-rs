# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `11fa74f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,005 | 15,745 | 0.8895× | 0.89× | ✅ |
| echo-1k | 17,061 | 18,711 | 0.9118× | 0.91× | ✅ |
| json | 22,322 | 23,652 | 0.9438× | 0.95× | ✅ |
| service-health | 16,624 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 6,976 | 8,472 | 0.8235× | 0.81× | ✅ |
| timer | 206,106 | 328,234 | 0.6279× | 0.63× | ✅ |
| app | 130,624 | 141,664 | 0.9221× | 0.92× | ✅ |
| http2 | 19,949 | 21,366 | 0.9337× | 0.92× | ✅ |
| table | 224,116 | 247,602 | 0.9051× | 0.91× | ✅ |
| channel | 92,225 | 101,626 | 0.9075× | 0.9× | ✅ |
| task | 33,057 | 33,464 | 0.9878× | 0.98× | ✅ |
| mysql | 50,852 | 52,164 | 0.9748× | 0.97× | ✅ |
| http-client | 35,587 | 37,701 | 0.9439× | 0.93× | ✅ |
| gzip | 194,473 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,094 | 181,592 | 0.9917× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,114 | 0.9512× | 0.95× | ✅ |
| connect | 18,547 | 20,536 | 0.9031× | 0.89× | ✅ |
| https | 106,871 | 109,316 | 0.9776× | 0.98× | ✅ |
| wss | 102,090 | 105,220 | 0.9703× | 0.97× | ✅ |
| atomic | 51,142 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,025 | 17,770 | 0.9018× | 0.89× | ✅ |
| http2-concurrent | 358,447 | 419,423 | 0.8546× | 0.85× | ✅ |
| websocket-64k | 90,291 | 159,942 | 0.5645× | 0.57× | ✅ |
| websocket-fragmented | 11,369 | 17,331 | 0.6560× | 0.65× | ✅ |
| upload | 417,602 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,292 | 64,802 | 0.5137× | 0.52× | ✅ |
| client | 19,031 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,240 | 21,775 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,318 | 25,377 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,897 | 25,929 | 0.9217× | 0.92× | ✅ |
| curl | 84,290 | 87,957 | 0.9583× | 0.96× | ✅ |
| dns | 231,227 | 234,684 | 0.9853× | 0.99× | ✅ |
| file | 110,167 | 139,970 | 0.7871× | 0.79× | ✅ |

Geometric mean 0.8414×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
