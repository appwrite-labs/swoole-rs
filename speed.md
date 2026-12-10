# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `855509e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,758 | 0.9044× | 0.91× | ✅ |
| json | 22,144 | 23,633 | 0.9370× | 0.95× | ✅ |
| service-health | 16,507 | 18,355 | 0.8993× | 0.91× | ✅ |
| websocket | 7,001 | 8,506 | 0.8231× | 0.82× | ✅ |
| timer | 206,236 | 328,502 | 0.6278× | 0.63× | ✅ |
| app | 130,068 | 141,501 | 0.9192× | 0.92× | ✅ |
| http2 | 20,003 | 21,354 | 0.9367× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,523 | 0.9822× | 0.98× | ✅ |
| mysql | 50,716 | 52,295 | 0.9698× | 0.97× | ✅ |
| http-client | 35,507 | 37,715 | 0.9414× | 0.93× | ✅ |
| gzip | 194,681 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,726 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,576 | 20,524 | 0.9051× | 0.89× | ✅ |
| https | 106,756 | 109,314 | 0.9766× | 0.98× | ✅ |
| wss | 102,113 | 105,217 | 0.9705× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,901 | 17,796 | 0.8935× | 0.89× | ✅ |
| http2-concurrent | 359,859 | 419,449 | 0.8579× | 0.85× | ✅ |
| websocket-64k | 84,927 | 159,946 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,337 | 0.6540× | 0.65× | ✅ |
| upload | 417,444 | 1,260,593 | 0.3311× | 0.34× | ✅ |
| static | 33,262 | 64,811 | 0.5132× | 0.52× | ✅ |
| client | 18,913 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,108 | 21,786 | 0.9230× | 0.93× | ✅ |
| pgsql | 23,181 | 25,412 | 0.9122× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,497 | 88,058 | 0.9596× | 0.96× | ✅ |
| dns | 231,760 | 234,446 | 0.9885× | 0.99× | ✅ |
| file | 104,156 | 134,341 | 0.7753× | 0.79× | ✅ |

Geometric mean 0.8369×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
