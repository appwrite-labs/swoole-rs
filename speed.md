# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `50b6b13` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,904 | 15,795 | 0.8802× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,144 | 23,633 | 0.9370× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,505 | 0.8232× | 0.82× | ✅ |
| timer | 205,920 | 327,639 | 0.6285× | 0.63× | ✅ |
| app | 130,091 | 141,556 | 0.9190× | 0.92× | ✅ |
| http2 | 19,994 | 21,351 | 0.9364× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,931 | 33,520 | 0.9824× | 0.98× | ✅ |
| mysql | 50,717 | 52,291 | 0.9699× | 0.97× | ✅ |
| http-client | 35,512 | 37,712 | 0.9416× | 0.93× | ✅ |
| gzip | 194,689 | 197,661 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,137 | 0.9495× | 0.95× | ✅ |
| connect | 18,576 | 20,589 | 0.9022× | 0.89× | ✅ |
| https | 106,752 | 109,369 | 0.9761× | 0.98× | ✅ |
| wss | 102,118 | 105,244 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,700 | 0.9868× | 0.98× | ✅ |
| process-mode | 15,902 | 17,823 | 0.8922× | 0.89× | ✅ |
| http2-concurrent | 359,838 | 422,100 | 0.8525× | 0.85× | ✅ |
| websocket-64k | 84,934 | 160,007 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,335 | 17,419 | 0.6507× | 0.65× | ✅ |
| upload | 417,443 | 1,260,679 | 0.3311× | 0.34× | ✅ |
| static | 33,309 | 64,843 | 0.5137× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,118 | 21,785 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,182 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,240 | 87,876 | 0.9586× | 0.96× | ✅ |
| dns | 231,291 | 234,919 | 0.9846× | 0.99× | ✅ |
| file | 104,170 | 134,599 | 0.7739× | 0.79× | ✅ |

Geometric mean 0.8364×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
