# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `33cf2a7` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,000 | 15,744 | 0.8892× | 0.89× | ✅ |
| echo-1k | 17,067 | 18,711 | 0.9122× | 0.91× | ✅ |
| json | 22,332 | 23,652 | 0.9442× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 6,995 | 8,475 | 0.8254× | 0.82× | ✅ |
| timer | 206,097 | 328,252 | 0.6279× | 0.63× | ✅ |
| app | 130,605 | 141,736 | 0.9215× | 0.92× | ✅ |
| http2 | 19,940 | 21,370 | 0.9331× | 0.92× | ✅ |
| table | 224,627 | 247,606 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,056 | 33,465 | 0.9878× | 0.98× | ✅ |
| mysql | 50,847 | 52,168 | 0.9747× | 0.97× | ✅ |
| http-client | 35,607 | 37,698 | 0.9445× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,151 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,925 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,719 | 8,114 | 0.9513× | 0.95× | ✅ |
| connect | 18,549 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,873 | 109,319 | 0.9776× | 0.98× | ✅ |
| wss | 102,106 | 105,206 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,024 | 17,785 | 0.9010× | 0.89× | ✅ |
| http2-concurrent | 358,478 | 419,425 | 0.8547× | 0.85× | ✅ |
| websocket-64k | 84,915 | 159,942 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,359 | 17,334 | 0.6553× | 0.65× | ✅ |
| upload | 417,612 | 1,260,677 | 0.3313× | 0.34× | ✅ |
| static | 33,368 | 64,878 | 0.5143× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,230 | 21,776 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,314 | 25,377 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,346 | 87,832 | 0.9603× | 0.96× | ✅ |
| dns | 230,818 | 234,677 | 0.9836× | 0.99× | ✅ |
| file | 110,169 | 140,059 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
