# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,795 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,495 | 0.8262× | 0.82× | ✅ |
| timer | 206,013 | 328,310 | 0.6275× | 0.63× | ✅ |
| app | 130,614 | 141,678 | 0.9219× | 0.92× | ✅ |
| http2 | 19,947 | 21,366 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,052 | 33,465 | 0.9877× | 0.98× | ✅ |
| mysql | 50,851 | 52,168 | 0.9748× | 0.97× | ✅ |
| http-client | 35,598 | 37,699 | 0.9443× | 0.93× | ✅ |
| gzip | 194,473 | 197,424 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,151 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,114 | 0.9512× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,901 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,046 | 17,835 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 360,786 | 422,461 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,959 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,410 | 0.6552× | 0.65× | ✅ |
| upload | 417,648 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,306 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,771 | 0.9293× | 0.93× | ✅ |
| pgsql | 23,317 | 25,376 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,525 | 88,006 | 0.9604× | 0.96× | ✅ |
| dns | 231,519 | 234,689 | 0.9865× | 0.99× | ✅ |
| file | 110,160 | 139,686 | 0.7886× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
