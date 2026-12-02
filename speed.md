# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `33cf2a7` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,762 | 0.9111× | 0.91× | ✅ |
| json | 22,347 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,498 | 0.8259× | 0.82× | ✅ |
| timer | 206,013 | 328,327 | 0.6275× | 0.63× | ✅ |
| app | 130,623 | 141,685 | 0.9219× | 0.92× | ✅ |
| http2 | 19,941 | 21,369 | 0.9332× | 0.92× | ✅ |
| table | 224,175 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,223 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,053 | 33,461 | 0.9878× | 0.98× | ✅ |
| mysql | 50,851 | 52,164 | 0.9748× | 0.97× | ✅ |
| http-client | 35,618 | 37,701 | 0.9448× | 0.93× | ✅ |
| gzip | 194,470 | 197,424 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,362 | 0.5082× | 0.5× | ✅ |
| udp | 7,718 | 8,114 | 0.9513× | 0.95× | ✅ |
| connect | 18,586 | 20,597 | 0.9024× | 0.89× | ✅ |
| https | 106,896 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,239 | 0.9705× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,050 | 17,832 | 0.9000× | 0.89× | ✅ |
| http2-concurrent | 360,712 | 422,365 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,961 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,413 | 0.6550× | 0.65× | ✅ |
| upload | 417,645 | 1,260,751 | 0.3313× | 0.34× | ✅ |
| static | 33,299 | 64,809 | 0.5138× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,772 | 0.9293× | 0.93× | ✅ |
| pgsql | 23,320 | 25,378 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 88,012 | 0.9586× | 0.96× | ✅ |
| dns | 231,221 | 234,582 | 0.9857× | 0.99× | ✅ |
| file | 110,159 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
