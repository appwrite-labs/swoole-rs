# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `5258651` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,495 | 0.8262× | 0.82× | ✅ |
| timer | 205,986 | 328,635 | 0.6268× | 0.63× | ✅ |
| app | 130,610 | 141,705 | 0.9217× | 0.92× | ✅ |
| http2 | 19,944 | 21,366 | 0.9335× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,627 | 0.9074× | 0.9× | ✅ |
| task | 33,056 | 33,461 | 0.9879× | 0.98× | ✅ |
| mysql | 50,847 | 52,164 | 0.9748× | 0.97× | ✅ |
| http-client | 35,607 | 37,697 | 0.9446× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,592 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,925 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,114 | 0.9512× | 0.95× | ✅ |
| connect | 18,549 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,873 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,216 | 0.9705× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,024 | 17,786 | 0.9009× | 0.89× | ✅ |
| http2-concurrent | 358,478 | 419,424 | 0.8547× | 0.85× | ✅ |
| websocket-64k | 84,915 | 159,942 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,359 | 17,331 | 0.6554× | 0.65× | ✅ |
| upload | 417,612 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,292 | 64,802 | 0.5137× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,229 | 21,776 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,320 | 25,377 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,369 | 87,832 | 0.9606× | 0.96× | ✅ |
| dns | 231,336 | 234,292 | 0.9874× | 0.99× | ✅ |
| file | 110,155 | 140,063 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
