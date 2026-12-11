# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `9fa0a8f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,741 | 0.8833× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,703 | 0.9071× | 0.91× | ✅ |
| json | 22,149 | 23,579 | 0.9394× | 0.95× | ✅ |
| service-health | 16,504 | 18,351 | 0.8994× | 0.91× | ✅ |
| websocket | 7,006 | 8,479 | 0.8262× | 0.82× | ✅ |
| timer | 205,934 | 327,489 | 0.6288× | 0.63× | ✅ |
| app | 130,084 | 141,440 | 0.9197× | 0.92× | ✅ |
| http2 | 19,990 | 21,355 | 0.9361× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,517 | 0.9824× | 0.98× | ✅ |
| mysql | 50,717 | 52,292 | 0.9699× | 0.97× | ✅ |
| http-client | 35,544 | 37,713 | 0.9425× | 0.93× | ✅ |
| gzip | 194,685 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,730 | 8,136 | 0.9500× | 0.95× | ✅ |
| connect | 18,600 | 20,528 | 0.9061× | 0.89× | ✅ |
| https | 106,746 | 109,310 | 0.9765× | 0.98× | ✅ |
| wss | 102,117 | 105,230 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,903 | 17,792 | 0.8938× | 0.89× | ✅ |
| http2-concurrent | 359,868 | 419,447 | 0.8580× | 0.85× | ✅ |
| websocket-64k | 84,933 | 159,946 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,340 | 0.6537× | 0.65× | ✅ |
| upload | 417,434 | 1,260,596 | 0.3311× | 0.34× | ✅ |
| static | 33,395 | 64,887 | 0.5147× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,112 | 21,786 | 0.9232× | 0.93× | ✅ |
| pgsql | 23,182 | 25,411 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,747 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,253 | 87,880 | 0.9587× | 0.96× | ✅ |
| dns | 231,212 | 234,552 | 0.9858× | 0.99× | ✅ |
| file | 104,169 | 134,272 | 0.7758× | 0.79× | ✅ |

Geometric mean 0.8373×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
