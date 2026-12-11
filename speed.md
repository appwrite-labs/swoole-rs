# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b05915d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,796 | 0.8803× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,144 | 23,633 | 0.9370× | 0.95× | ✅ |
| service-health | 16,505 | 18,351 | 0.8994× | 0.91× | ✅ |
| websocket | 7,001 | 8,506 | 0.8231× | 0.82× | ✅ |
| timer | 205,941 | 327,487 | 0.6289× | 0.63× | ✅ |
| app | 130,107 | 141,425 | 0.9200× | 0.92× | ✅ |
| http2 | 19,998 | 21,351 | 0.9366× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,521 | 0.9824× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9700× | 0.97× | ✅ |
| http-client | 35,507 | 37,712 | 0.9415× | 0.93× | ✅ |
| gzip | 194,744 | 197,661 | 0.9852× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,777 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,730 | 8,137 | 0.9500× | 0.95× | ✅ |
| connect | 18,604 | 20,528 | 0.9063× | 0.89× | ✅ |
| https | 106,746 | 109,310 | 0.9765× | 0.98× | ✅ |
| wss | 102,117 | 105,227 | 0.9704× | 0.97× | ✅ |
| atomic | 51,012 | 51,703 | 0.9866× | 0.98× | ✅ |
| process-mode | 15,899 | 17,793 | 0.8936× | 0.89× | ✅ |
| http2-concurrent | 359,881 | 419,444 | 0.8580× | 0.85× | ✅ |
| websocket-64k | 84,932 | 159,950 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,340 | 0.6539× | 0.65× | ✅ |
| upload | 417,428 | 1,260,593 | 0.3311× | 0.34× | ✅ |
| static | 33,366 | 64,858 | 0.5144× | 0.52× | ✅ |
| client | 18,913 | 20,465 | 0.9242× | 0.93× | ✅ |
| socket | 20,113 | 21,785 | 0.9232× | 0.93× | ✅ |
| pgsql | 23,183 | 25,408 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,235 | 87,880 | 0.9585× | 0.96× | ✅ |
| dns | 231,712 | 234,616 | 0.9876× | 0.99× | ✅ |
| file | 104,170 | 134,338 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8370×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
