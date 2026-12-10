# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `84dabc3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,796 | 0.8803× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,147 | 23,633 | 0.9371× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,505 | 0.8232× | 0.82× | ✅ |
| timer | 205,951 | 327,597 | 0.6287× | 0.63× | ✅ |
| app | 130,122 | 141,514 | 0.9195× | 0.92× | ✅ |
| http2 | 19,994 | 21,351 | 0.9364× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,520 | 0.9824× | 0.98× | ✅ |
| mysql | 50,717 | 52,289 | 0.9699× | 0.97× | ✅ |
| http-client | 35,543 | 37,712 | 0.9425× | 0.93× | ✅ |
| gzip | 194,714 | 197,661 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,385 | 0.4977× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,576 | 20,524 | 0.9051× | 0.89× | ✅ |
| https | 106,756 | 109,322 | 0.9765× | 0.98× | ✅ |
| wss | 102,113 | 105,230 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,906 | 17,792 | 0.8940× | 0.89× | ✅ |
| http2-concurrent | 359,805 | 419,443 | 0.8578× | 0.85× | ✅ |
| websocket-64k | 84,932 | 159,950 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,335 | 17,340 | 0.6537× | 0.65× | ✅ |
| upload | 417,423 | 1,260,596 | 0.3311× | 0.34× | ✅ |
| static | 33,233 | 64,753 | 0.5132× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,108 | 21,785 | 0.9230× | 0.93× | ✅ |
| pgsql | 23,182 | 25,410 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,744 | 25,916 | 0.9162× | 0.92× | ✅ |
| curl | 84,311 | 88,052 | 0.9575× | 0.96× | ✅ |
| dns | 230,956 | 234,492 | 0.9849× | 0.99× | ✅ |
| file | 104,172 | 134,341 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8368×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
