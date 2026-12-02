# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `321fb6c` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,999 | 15,741 | 0.8893× | 0.89× | ✅ |
| echo-1k | 17,057 | 18,707 | 0.9118× | 0.91× | ✅ |
| json | 22,320 | 23,648 | 0.9438× | 0.95× | ✅ |
| service-health | 16,622 | 18,349 | 0.9059× | 0.91× | ✅ |
| websocket | 6,978 | 8,479 | 0.8230× | 0.81× | ✅ |
| timer | 206,082 | 328,276 | 0.6278× | 0.63× | ✅ |
| app | 130,564 | 141,677 | 0.9216× | 0.92× | ✅ |
| http2 | 19,977 | 21,370 | 0.9348× | 0.92× | ✅ |
| table | 224,110 | 247,602 | 0.9051× | 0.91× | ✅ |
| channel | 92,219 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,129 | 33,574 | 0.9867× | 0.98× | ✅ |
| mysql | 50,919 | 52,385 | 0.9720× | 0.97× | ✅ |
| http-client | 35,581 | 37,710 | 0.9435× | 0.93× | ✅ |
| gzip | 194,577 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,115 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,948 | 0.9732× | 0.96× | ✅ |
| tcp-eof | 5,287 | 10,385 | 0.5091× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9512× | 0.95× | ✅ |
| connect | 18,659 | 20,601 | 0.9058× | 0.89× | ✅ |
| https | 106,901 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,108 | 105,232 | 0.9703× | 0.97× | ✅ |
| atomic | 51,143 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,038 | 17,832 | 0.8994× | 0.89× | ✅ |
| http2-concurrent | 360,902 | 422,452 | 0.8543× | 0.85× | ✅ |
| websocket-64k | 90,335 | 160,003 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,421 | 17,413 | 0.6559× | 0.65× | ✅ |
| upload | 417,639 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,458 | 64,892 | 0.5156× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,243 | 21,771 | 0.9298× | 0.93× | ✅ |
| pgsql | 23,312 | 25,376 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,889 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,533 | 88,020 | 0.9604× | 0.96× | ✅ |
| dns | 231,402 | 234,554 | 0.9866× | 0.99× | ✅ |
| file | 110,119 | 139,685 | 0.7883× | 0.79× | ✅ |

Geometric mean 0.8415×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
