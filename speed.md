# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `4804557` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,796 | 0.8803× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,758 | 0.9044× | 0.91× | ✅ |
| json | 22,149 | 23,630 | 0.9373× | 0.95× | ✅ |
| service-health | 16,505 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,001 | 8,506 | 0.8231× | 0.82× | ✅ |
| timer | 206,465 | 328,851 | 0.6278× | 0.63× | ✅ |
| app | 130,177 | 141,459 | 0.9202× | 0.92× | ✅ |
| http2 | 19,990 | 21,355 | 0.9361× | 0.92× | ✅ |
| table | 222,452 | 247,213 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,931 | 33,520 | 0.9824× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9700× | 0.97× | ✅ |
| http-client | 35,544 | 37,710 | 0.9426× | 0.93× | ✅ |
| gzip | 194,678 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,730 | 8,136 | 0.9501× | 0.95× | ✅ |
| connect | 18,600 | 20,593 | 0.9032× | 0.89× | ✅ |
| https | 106,751 | 109,369 | 0.9761× | 0.98× | ✅ |
| wss | 102,117 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,899 | 17,831 | 0.8916× | 0.89× | ✅ |
| http2-concurrent | 359,767 | 422,113 | 0.8523× | 0.85× | ✅ |
| websocket-64k | 84,931 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,416 | 0.6510× | 0.65× | ✅ |
| upload | 417,437 | 1,260,677 | 0.3311× | 0.34× | ✅ |
| static | 33,330 | 64,836 | 0.5141× | 0.52× | ✅ |
| client | 18,913 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,113 | 21,782 | 0.9234× | 0.93× | ✅ |
| pgsql | 23,183 | 25,410 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,296 | 88,056 | 0.9573× | 0.96× | ✅ |
| dns | 231,427 | 234,959 | 0.9850× | 0.99× | ✅ |
| file | 104,167 | 134,341 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8365×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
